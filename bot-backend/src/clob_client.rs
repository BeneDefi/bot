use crate::config::Config;
use crate::error::{BotError, BotResult};
use crate::signer::L1AuthSigner;
use crate::types::{Market, OrderBook, OrderBookLevel, SignedOrder, Token, Side};
use chrono::Utc;
use reqwest::{header, Client, StatusCode};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tracing::{debug, error, info, instrument, warn};

const REQUEST_TIMEOUT_SECS: u64 = 30;
const MAX_RETRIES: u32 = 3;
const RETRY_BASE_DELAY_MS: u64 = 500;

#[derive(Debug, Deserialize)]
struct GammaMarketResponse {
    #[serde(default)]
    condition_id: Option<String>,
    #[serde(default)]
    question_id: Option<String>,
    question: Option<String>,
    slug: Option<String>,
    #[serde(default)]
    tokens: Option<Vec<GammaToken>>,
    end_date_iso: Option<String>,
    #[serde(default)]
    active: Option<bool>,
    #[serde(default)]
    closed: Option<bool>,
    #[serde(default)]
    volume: Option<String>,
    #[serde(default, alias = "volumeNum")]
    volume_num: Option<f64>,
    #[serde(default)]
    liquidity: Option<String>,
    #[serde(default, alias = "liquidityNum")]
    liquidity_num: Option<f64>,
    #[serde(default)]
    neg_risk: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct GammaToken {
    token_id: Option<String>,
    outcome: Option<String>,
    price: Option<String>,
    #[serde(default)]
    winner: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ClobOrderBookResponse {
    market: Option<String>,
    asset_id: Option<String>,
    bids: Option<Vec<ClobOrderBookLevel>>,
    asks: Option<Vec<ClobOrderBookLevel>>,
    hash: Option<String>,
    timestamp: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ClobOrderBookLevel {
    price: Option<String>,
    size: Option<String>,
}

#[derive(Debug, Serialize)]
struct OrderPayload {
    order: OrderPayloadInner,
    owner: String,
    #[serde(rename = "orderType")]
    order_type: String,
}

#[derive(Debug, Serialize)]
struct OrderPayloadInner {
    salt: String,
    maker: String,
    signer: String,
    taker: String,
    #[serde(rename = "tokenId")]
    token_id: String,
    #[serde(rename = "makerAmount")]
    maker_amount: String,
    #[serde(rename = "takerAmount")]
    taker_amount: String,
    expiration: String,
    nonce: String,
    #[serde(rename = "feeRateBps")]
    fee_rate_bps: String,
    side: String,
    #[serde(rename = "signatureType")]
    signature_type: u8,
    signature: String,
}

#[derive(Debug, Deserialize)]
struct OrderSubmitResponse {
    success: Option<bool>,
    #[serde(rename = "orderID")]
    order_id: Option<String>,
    #[serde(rename = "errorMsg")]
    error_msg: Option<String>,
}

pub struct ClobClient {
    http_client: Client,
    config: Config,
    l1_signer: Option<L1AuthSigner>,
    rate_limit_remaining: Arc<RwLock<u32>>,
    last_request_time: Arc<RwLock<std::time::Instant>>,
}

impl ClobClient {
    pub fn new(config: Config) -> BotResult<Self> {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/json"),
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/json"),
        );
        headers.insert(
            header::USER_AGENT,
            header::HeaderValue::from_static("polymarket-arb-bot/3.5.0"),
        );

        let http_client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .pool_max_idle_per_host(10)
            .gzip(true)
            .build()
            .map_err(|e| BotError::Config(format!("Failed to create HTTP client: {}", e)))?;

        let l1_signer = L1AuthSigner::new(&config).ok();

        Ok(Self {
            http_client,
            config,
            l1_signer,
            rate_limit_remaining: Arc::new(RwLock::new(100)),
            last_request_time: Arc::new(RwLock::new(std::time::Instant::now())),
        })
    }

    async fn check_rate_limit(&self) -> BotResult<()> {
        let remaining = *self.rate_limit_remaining.read().await;
        if remaining < 5 {
            let last_request = *self.last_request_time.read().await;
            let elapsed = last_request.elapsed();
            if elapsed < Duration::from_secs(1) {
                let sleep_duration = Duration::from_secs(1) - elapsed;
                tokio::time::sleep(sleep_duration).await;
            }
        }
        Ok(())
    }

    async fn update_rate_limit(&self, headers: &header::HeaderMap) {
        if let Some(remaining) = headers.get("x-ratelimit-remaining") {
            if let Ok(val) = remaining.to_str() {
                if let Ok(num) = val.parse::<u32>() {
                    *self.rate_limit_remaining.write().await = num;
                }
            }
        }
        *self.last_request_time.write().await = std::time::Instant::now();
    }

    async fn request_with_retry<T, F, Fut>(&self, operation: &str, f: F) -> BotResult<T>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = BotResult<T>>,
    {
        let mut last_error = None;
        for attempt in 0..MAX_RETRIES {
            self.check_rate_limit().await?;

            match f().await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    if e.is_retryable() && attempt < MAX_RETRIES - 1 {
                        let jitter = rand::random::<u64>() % 200;
                        let delay = RETRY_BASE_DELAY_MS * 2u64.pow(attempt) + jitter;
                        warn!(
                            operation = %operation,
                            attempt = attempt + 1,
                            delay_ms = delay,
                            error = %e,
                            "Request failed, retrying"
                        );
                        tokio::time::sleep(Duration::from_millis(delay)).await;
                        last_error = Some(e);
                    } else {
                        return Err(e);
                    }
                }
            }
        }
        Err(last_error.unwrap_or_else(|| BotError::Internal("Unknown error".into())))
    }

    async fn add_l1_auth_headers(
        &self,
        builder: reqwest::RequestBuilder,
    ) -> BotResult<reqwest::RequestBuilder> {
        if let Some(ref signer) = self.l1_signer {
            let timestamp = Utc::now().timestamp();
            let nonce = timestamp as u64;
            let (signature, address) = signer.sign_l1_auth(timestamp, nonce).await?;

            Ok(builder
                .header("POLY_ADDRESS", address)
                .header("POLY_SIGNATURE", signature)
                .header("POLY_TIMESTAMP", timestamp.to_string())
                .header("POLY_NONCE", nonce.to_string()))
        } else {
            Ok(builder)
        }
    }

    #[instrument(skip(self))]
    pub async fn fetch_markets(&self) -> BotResult<Vec<Market>> {
        self.request_with_retry("fetch_markets", || async {
            let url = format!("{}/markets", self.config.gamma_api_url);
            debug!(url = %url, "Fetching markets from Gamma API");

            let response = self
                .http_client
                .get(&url)
                .query(&[("active", "true"), ("closed", "false"), ("limit", "1000")])
                .send()
                .await?;

            self.update_rate_limit(response.headers()).await;

            let status = response.status();
            if !status.is_success() {
                let body = response.text().await.unwrap_or_default();
                return Err(BotError::Api {
                    code: status.as_u16(),
                    message: body,
                });
            }

            let gamma_markets: Vec<GammaMarketResponse> = response.json().await?;

            let markets: Vec<Market> = gamma_markets
                .into_iter()
                .filter_map(|m| {
                    let condition_id = m.condition_id?;
                    let tokens = m.tokens?;
                    if tokens.is_empty() {
                        return None;
                    }

                    let volume = m
                        .volume_num
                        .map(Decimal::from_f64_retain)
                        .flatten()
                        .or_else(|| m.volume.as_ref().and_then(|s| Decimal::from_str(s).ok()))
                        .unwrap_or_default();

                    let liquidity = m
                        .liquidity_num
                        .map(Decimal::from_f64_retain)
                        .flatten()
                        .or_else(|| m.liquidity.as_ref().and_then(|s| Decimal::from_str(s).ok()))
                        .unwrap_or_default();

                    Some(Market {
                        condition_id: condition_id.clone(),
                        question_id: m.question_id.unwrap_or_else(|| condition_id.clone()),
                        question: m.question.unwrap_or_default(),
                        slug: m.slug.unwrap_or_default(),
                        tokens: tokens
                            .into_iter()
                            .filter_map(|t| {
                                Some(Token {
                                    token_id: t.token_id?,
                                    outcome: t.outcome.unwrap_or_else(|| "Unknown".into()),
                                    price: Decimal::from_str(&t.price?).ok()?,
                                    winner: t.winner.unwrap_or(false),
                                })
                            })
                            .collect(),
                        end_date_iso: m.end_date_iso,
                        active: m.active.unwrap_or(true),
                        closed: m.closed.unwrap_or(false),
                        volume,
                        liquidity,
                        neg_risk: m.neg_risk.unwrap_or(false),
                    })
                })
                .filter(|m| m.tokens.len() >= 2 && m.active && !m.closed)
                .collect();

            info!(count = markets.len(), "Fetched markets");
            Ok(markets)
        })
        .await
    }

    #[instrument(skip(self), fields(token_id = %token_id))]
    pub async fn get_order_book(&self, token_id: &str) -> BotResult<OrderBook> {
        self.request_with_retry("get_order_book", || async {
            let url = format!("{}/book", self.config.clob_api_url);

            let response = self
                .http_client
                .get(&url)
                .query(&[("token_id", token_id)])
                .send()
                .await?;

            self.update_rate_limit(response.headers()).await;

            let status = response.status();
            if !status.is_success() {
                let body = response.text().await.unwrap_or_default();
                return Err(BotError::Api {
                    code: status.as_u16(),
                    message: body,
                });
            }

            let clob_book: ClobOrderBookResponse = response.json().await?;

            let mut bids: Vec<OrderBookLevel> = clob_book
                .bids
                .unwrap_or_default()
                .into_iter()
                .filter_map(|l| {
                    Some(OrderBookLevel {
                        price: Decimal::from_str(&l.price?).ok()?,
                        size: Decimal::from_str(&l.size?).ok()?,
                    })
                })
                .collect();

            let mut asks: Vec<OrderBookLevel> = clob_book
                .asks
                .unwrap_or_default()
                .into_iter()
                .filter_map(|l| {
                    Some(OrderBookLevel {
                        price: Decimal::from_str(&l.price?).ok()?,
                        size: Decimal::from_str(&l.size?).ok()?,
                    })
                })
                .collect();

            bids.sort_by(|a, b| b.price.cmp(&a.price));
            asks.sort_by(|a, b| a.price.cmp(&b.price));

            Ok(OrderBook {
                market_id: clob_book.market.unwrap_or_default(),
                token_id: token_id.to_string(),
                bids,
                asks,
                timestamp: Utc::now(),
            })
        })
        .await
    }

    #[instrument(skip(self, signed_order), fields(token_id = %signed_order.order.token_id))]
    pub async fn submit_order(&self, signed_order: &SignedOrder) -> BotResult<String> {
        self.request_with_retry("submit_order", || async {
            let url = format!("{}/order", self.config.clob_api_url);

            let payload = self.build_order_payload(signed_order)?;

            let builder = self.http_client.post(&url).json(&payload);
            let builder = self.add_l1_auth_headers(builder).await?;

            let response = builder.send().await?;
            self.update_rate_limit(response.headers()).await;

            let status = response.status();
            let body = response.text().await.unwrap_or_default();

            if !status.is_success() {
                if status == StatusCode::TOO_MANY_REQUESTS {
                    return Err(BotError::RateLimited { retry_after_ms: 1000 });
                }
                return Err(BotError::Api {
                    code: status.as_u16(),
                    message: body,
                });
            }

            let result: OrderSubmitResponse = serde_json::from_str(&body)?;

            if let Some(error_msg) = result.error_msg {
                if !error_msg.is_empty() {
                    return Err(BotError::OrderRejected { reason: error_msg });
                }
            }

            result
                .order_id
                .ok_or_else(|| BotError::Internal("No order ID in response".into()))
        })
        .await
    }

    fn build_order_payload(&self, signed_order: &SignedOrder) -> BotResult<OrderPayload> {
        let order = &signed_order.order;

        let (side_str, maker_amount, taker_amount) = match order.side {
            Side::Buy => {
                let usdc_amount = (order.size * order.price * Decimal::from(1_000_000))
                    .round()
                    .to_string();
                let token_amount = (order.size * Decimal::from(1_000_000)).round().to_string();
                ("BUY", usdc_amount, token_amount)
            }
            Side::Sell => {
                let token_amount = (order.size * Decimal::from(1_000_000)).round().to_string();
                let usdc_amount = (order.size * order.price * Decimal::from(1_000_000))
                    .round()
                    .to_string();
                ("SELL", token_amount, usdc_amount)
            }
        };

        Ok(OrderPayload {
            order: OrderPayloadInner {
                salt: uuid::Uuid::new_v4().to_string(),
                maker: signed_order.maker.clone(),
                signer: signed_order.maker.clone(),
                taker: "0x0000000000000000000000000000000000000000".into(),
                token_id: order.token_id.clone(),
                maker_amount,
                taker_amount,
                expiration: order.expiration.to_string(),
                nonce: order.nonce.to_string(),
                fee_rate_bps: order.fee_rate_bps.to_string(),
                side: side_str.into(),
                signature_type: match order.signature_type {
                    crate::types::SignatureType::Eoa => 0,
                    crate::types::SignatureType::PolyProxy => 1,
                    crate::types::SignatureType::PolyGnosisSafe => 2,
                },
                signature: signed_order.signature.clone(),
            },
            owner: signed_order.maker.clone(),
            order_type: format!("{}", order.order_type),
        })
    }

    #[instrument(skip(self))]
    pub async fn cancel_order(&self, order_id: &str) -> BotResult<()> {
        let url = format!("{}/order/{}", self.config.clob_api_url, order_id);

        let builder = self.http_client.delete(&url);
        let builder = self.add_l1_auth_headers(builder).await?;

        let response = builder.send().await?;
        self.update_rate_limit(response.headers()).await;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(BotError::Api {
                code: status.as_u16(),
                message: body,
            });
        }

        info!(order_id = %order_id, "Order cancelled");
        Ok(())
    }

    #[instrument(skip(self))]
    pub fn health_check(&self) -> BotResult<bool> {
        Ok(true)
    }

    pub fn config(&self) -> &Config {
        &self.config
    }
}
