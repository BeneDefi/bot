use crate::error::{BotError, BotResult};
use rust_decimal::Decimal;
use std::env;
use std::str::FromStr;

pub const POLYGON_CHAIN_ID: u64 = 137;
pub const CTF_EXCHANGE_ADDRESS: &str = "0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E";
pub const NEG_RISK_CTF_EXCHANGE: &str = "0xC5d563A36AE78145C45a50134d48A1215220f80a";
pub const USDC_ADDRESS: &str = "0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174";
pub const CLOB_API_URL: &str = "https://clob.polymarket.com";
pub const GAMMA_API_URL: &str = "https://gamma-api.polymarket.com";
pub const CLOB_WS_URL: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/market";
pub const CLOB_USER_WS_URL: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/user";

#[derive(Debug, Clone)]
pub struct Config {
    pub private_key: String,
    pub api_key: String,
    pub api_secret: String,
    pub api_passphrase: String,
    pub funder_address: Option<String>,
    pub proxy_address: Option<String>,
    pub chain_id: u64,
    pub clob_api_url: String,
    pub gamma_api_url: String,
    pub clob_ws_url: String,
    pub notification_port: u16,
    pub frontend_url: String,
    pub min_profit_threshold: Decimal,
    pub max_slippage_bps: u32,
    pub max_position_size_usdc: Decimal,
    pub usdc_size_per_trade: Decimal,
    pub scan_interval_ms: u64,
    pub execution_timeout_ms: u64,
    pub circuit_breaker_threshold: u32,
    pub circuit_breaker_window_secs: u64,
    pub circuit_breaker_cooldown_secs: u64,
    pub dry_run: bool,
    pub enable_execution: bool,
    pub log_level: String,
    pub max_concurrent_orders: usize,
    pub order_expiration_secs: i64,
    pub min_liquidity: Decimal,
    pub min_volume: Decimal,
    pub enable_metrics: bool,
    pub metrics_port: u16,
}

impl Config {
    pub fn from_env() -> BotResult<Self> {
        dotenv::dotenv().ok();

        let private_key = env::var("POLYGON_PRIVATE_KEY")
            .map_err(|_| BotError::Config("POLYGON_PRIVATE_KEY is required".into()))?;

        if private_key.is_empty()
            || private_key == "YOUR_POLYGON_PRIVATE_KEY_HERE"
            || private_key == "your_private_key_here"
        {
            return Err(BotError::Config(
                "POLYGON_PRIVATE_KEY must be set to a valid private key".into(),
            ));
        }

        let api_key = env::var("CLOB_API_KEY").unwrap_or_default();
        let api_secret = env::var("CLOB_API_SECRET").unwrap_or_default();
        let api_passphrase = env::var("CLOB_PASSPHRASE")
            .or_else(|_| env::var("CLOB_API_PASSPHRASE"))
            .unwrap_or_default();
        let funder_address = env::var("FUNDER_ADDRESS").ok().filter(|s| !s.is_empty());
        let proxy_address = env::var("PROXY_ADDRESS").ok().filter(|s| !s.is_empty());

        let min_profit_threshold = env::var("MIN_PROFIT_THRESHOLD")
            .ok()
            .and_then(|s| Decimal::from_str(&s).ok())
            .unwrap_or_else(|| Decimal::from_str("0.005").unwrap());

        let max_slippage_bps = env::var("MAX_SLIPPAGE_BPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(50);

        let max_position_size_usdc = env::var("MAX_POSITION_SIZE")
            .or_else(|_| env::var("MAX_POSITION_SIZE_USDC"))
            .ok()
            .and_then(|s| Decimal::from_str(&s).ok())
            .unwrap_or_else(|| Decimal::from_str("1000").unwrap());

        let usdc_size_per_trade = env::var("USDC_SIZE_PER_TRADE")
            .ok()
            .and_then(|s| Decimal::from_str(&s).ok())
            .unwrap_or_else(|| Decimal::from_str("100").unwrap());

        let scan_interval_ms = env::var("SCAN_INTERVAL_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5000);

        let execution_timeout_ms = env::var("EXECUTION_TIMEOUT_MS")
            .or_else(|_| env::var("ORDER_TIMEOUT_SECS").map(|s| format!("{}000", s)))
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(30000);

        let circuit_breaker_threshold = env::var("CIRCUIT_BREAKER_THRESHOLD")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);

        let circuit_breaker_window_secs = env::var("CIRCUIT_BREAKER_WINDOW_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(300);

        let circuit_breaker_cooldown_secs = env::var("CIRCUIT_BREAKER_TIMEOUT_SECS")
            .or_else(|_| env::var("CIRCUIT_BREAKER_COOLDOWN_SECS"))
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60);

        let dry_run = env::var("DRY_RUN")
            .map(|s| s.to_lowercase() == "true" || s == "1")
            .unwrap_or(true);

        let enable_execution = env::var("ENABLE_EXECUTION")
            .map(|s| s.to_lowercase() == "true" || s == "1")
            .unwrap_or(false);

        let log_level = env::var("LOG_LEVEL").unwrap_or_else(|_| "info".into());

        let notification_port = env::var("NOTIFICATION_SERVER_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3001);

        let frontend_url =
            env::var("FRONTEND_URL").unwrap_or_else(|_| "http://localhost:3000".into());

        let max_concurrent_orders = env::var("MAX_CONCURRENT_TRADES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3);

        let order_expiration_secs = env::var("ORDER_EXPIRATION_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(300);

        let min_liquidity = env::var("MIN_LIQUIDITY")
            .ok()
            .and_then(|s| Decimal::from_str(&s).ok())
            .unwrap_or_else(|| Decimal::from_str("500").unwrap());

        let min_volume = env::var("MIN_VOLUME")
            .ok()
            .and_then(|s| Decimal::from_str(&s).ok())
            .unwrap_or_else(|| Decimal::from_str("100").unwrap());

        let enable_metrics = env::var("ENABLE_METRICS")
            .map(|s| s.to_lowercase() == "true" || s == "1")
            .unwrap_or(false);

        let metrics_port = env::var("METRICS_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(9090);

        let config = Config {
            private_key,
            api_key,
            api_secret,
            api_passphrase,
            funder_address,
            proxy_address,
            chain_id: POLYGON_CHAIN_ID,
            clob_api_url: CLOB_API_URL.into(),
            gamma_api_url: GAMMA_API_URL.into(),
            clob_ws_url: CLOB_WS_URL.into(),
            notification_port,
            frontend_url,
            min_profit_threshold,
            max_slippage_bps,
            max_position_size_usdc,
            usdc_size_per_trade,
            scan_interval_ms,
            execution_timeout_ms,
            circuit_breaker_threshold,
            circuit_breaker_window_secs,
            circuit_breaker_cooldown_secs,
            dry_run,
            enable_execution,
            log_level,
            max_concurrent_orders,
            order_expiration_secs,
            min_liquidity,
            min_volume,
            enable_metrics,
            metrics_port,
        };

        config.validate()?;
        Ok(config)
    }

    pub fn has_api_credentials(&self) -> bool {
        !self.api_key.is_empty()
            && !self.api_secret.is_empty()
            && !self.api_passphrase.is_empty()
    }

    pub fn validate(&self) -> BotResult<()> {
        let key = self.private_key.trim_start_matches("0x");
        if key.len() != 64 {
            return Err(BotError::Config(
                "POLYGON_PRIVATE_KEY must be a valid 32-byte hex string (64 chars without 0x)".into(),
            ));
        }

        if !key.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(BotError::Config(
                "POLYGON_PRIVATE_KEY contains invalid hex characters".into(),
            ));
        }

        if self.min_profit_threshold <= Decimal::ZERO {
            return Err(BotError::Config(
                "MIN_PROFIT_THRESHOLD must be positive".into(),
            ));
        }

        if self.max_slippage_bps > 1000 {
            return Err(BotError::Config(
                "MAX_SLIPPAGE_BPS cannot exceed 1000 (10%)".into(),
            ));
        }

        if self.usdc_size_per_trade <= Decimal::ZERO {
            return Err(BotError::Config(
                "USDC_SIZE_PER_TRADE must be positive".into(),
            ));
        }

        if self.usdc_size_per_trade > self.max_position_size_usdc {
            return Err(BotError::Config(
                "USDC_SIZE_PER_TRADE cannot exceed MAX_POSITION_SIZE".into(),
            ));
        }

        Ok(())
    }

    pub fn get_signature_type(&self) -> u8 {
        if self.proxy_address.is_some() {
            1
        } else {
            0
        }
    }

    pub fn get_maker_address(&self) -> Option<&str> {
        self.funder_address.as_deref()
    }
}
