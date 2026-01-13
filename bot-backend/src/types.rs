use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Side {
    Buy,
    Sell,
}

impl std::fmt::Display for Side {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Side::Buy => write!(f, "BUY"),
            Side::Sell => write!(f, "SELL"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderType {
    #[serde(rename = "GTC")]
    GoodTilCancelled,
    #[serde(rename = "GTD")]
    GoodTilDate,
    #[serde(rename = "FOK")]
    FillOrKill,
    #[serde(rename = "IOC")]
    ImmediateOrCancel,
}

impl std::fmt::Display for OrderType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderType::GoodTilCancelled => write!(f, "GTC"),
            OrderType::GoodTilDate => write!(f, "GTD"),
            OrderType::FillOrKill => write!(f, "FOK"),
            OrderType::ImmediateOrCancel => write!(f, "IOC"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignatureType {
    #[serde(rename = "EOA")]
    Eoa = 0,
    #[serde(rename = "POLY_PROXY")]
    PolyProxy = 1,
    #[serde(rename = "POLY_GNOSIS_SAFE")]
    PolyGnosisSafe = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrategyType {
    SingleMarketArb,
    ProbabilityBonds,
    LiquidityProvider,
    MeanReversion,
    Contrarian,
    FavLongshot,
    Correlated,
    LiquidityImbalance,
}

impl StrategyType {
    pub fn display_name(&self) -> &'static str {
        match self {
            StrategyType::SingleMarketArb => "Single-Market Arb",
            StrategyType::ProbabilityBonds => "Probability Bonds",
            StrategyType::LiquidityProvider => "Liquidity Provider",
            StrategyType::MeanReversion => "Mean Reversion",
            StrategyType::Contrarian => "Contrarian",
            StrategyType::FavLongshot => "Fav-Longshot Bias",
            StrategyType::Correlated => "Correlated Markets",
            StrategyType::LiquidityImbalance => "Liquidity Imbalance",
        }
    }

    pub fn base_win_rate(&self) -> Decimal {
        match self {
            StrategyType::SingleMarketArb => dec!(1.00),
            StrategyType::ProbabilityBonds => dec!(0.98),
            StrategyType::LiquidityProvider => dec!(0.85),
            StrategyType::MeanReversion => dec!(0.70),
            StrategyType::Contrarian => dec!(0.68),
            StrategyType::FavLongshot => dec!(0.65),
            StrategyType::Correlated => dec!(0.58),
            StrategyType::LiquidityImbalance => dec!(0.52),
        }
    }

    pub fn default_max_slippage_bps(&self) -> u32 {
        match self {
            StrategyType::SingleMarketArb => 10,
            StrategyType::ProbabilityBonds => 20,
            StrategyType::LiquidityProvider => 5,
            StrategyType::MeanReversion => 30,
            StrategyType::Contrarian => 40,
            StrategyType::FavLongshot => 50,
            StrategyType::Correlated => 40,
            StrategyType::LiquidityImbalance => 25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Market {
    pub condition_id: String,
    pub question_id: String,
    pub question: String,
    pub slug: String,
    pub tokens: Vec<Token>,
    pub end_date_iso: Option<String>,
    pub active: bool,
    pub closed: bool,
    pub volume: Decimal,
    pub liquidity: Decimal,
    pub neg_risk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub token_id: String,
    pub outcome: String,
    pub price: Decimal,
    pub winner: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBook {
    pub market_id: String,
    pub token_id: String,
    pub bids: Vec<OrderBookLevel>,
    pub asks: Vec<OrderBookLevel>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookLevel {
    pub price: Decimal,
    pub size: Decimal,
}

impl OrderBook {
    pub fn best_bid(&self) -> Option<&OrderBookLevel> {
        self.bids.first()
    }

    pub fn best_ask(&self) -> Option<&OrderBookLevel> {
        self.asks.first()
    }

    pub fn mid_price(&self) -> Option<Decimal> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) => Some((bid.price + ask.price) / dec!(2)),
            _ => None,
        }
    }

    pub fn spread(&self) -> Option<Decimal> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) => Some(ask.price - bid.price),
            _ => None,
        }
    }

    pub fn spread_bps(&self) -> Option<u32> {
        match (self.spread(), self.mid_price()) {
            (Some(spread), Some(mid)) if mid > Decimal::ZERO => {
                Some(((spread / mid) * dec!(10000)).round().to_string().parse().unwrap_or(0))
            }
            _ => None,
        }
    }

    pub fn total_bid_depth(&self) -> Decimal {
        self.bids.iter().map(|l| l.size).sum()
    }

    pub fn total_ask_depth(&self) -> Decimal {
        self.asks.iter().map(|l| l.size).sum()
    }

    pub fn imbalance(&self) -> Decimal {
        let bid_depth = self.total_bid_depth();
        let ask_depth = self.total_ask_depth();
        let total = bid_depth + ask_depth;
        if total > Decimal::ZERO {
            (bid_depth - ask_depth) / total
        } else {
            Decimal::ZERO
        }
    }

    pub fn calculate_slippage(&self, side: Side, size: Decimal) -> Option<SlippageResult> {
        let levels = match side {
            Side::Buy => &self.asks,
            Side::Sell => &self.bids,
        };

        if levels.is_empty() {
            return None;
        }

        let mut remaining = size;
        let mut total_cost = Decimal::ZERO;
        let mut filled_size = Decimal::ZERO;
        let initial_price = levels[0].price;

        for level in levels {
            if remaining <= Decimal::ZERO {
                break;
            }

            let fill_amount = remaining.min(level.size);
            total_cost += fill_amount * level.price;
            filled_size += fill_amount;
            remaining -= fill_amount;
        }

        if filled_size == Decimal::ZERO {
            return None;
        }

        let avg_price = total_cost / filled_size;
        let slippage_bps = if initial_price > Decimal::ZERO {
            ((avg_price - initial_price).abs() / initial_price * dec!(10000))
                .round()
                .to_string()
                .parse::<u32>()
                .unwrap_or(0)
        } else {
            0
        };

        Some(SlippageResult {
            avg_price,
            initial_price,
            slippage_bps,
            filled_size,
            unfilled_size: remaining,
            total_cost,
        })
    }

    pub fn depth_at_price_level(&self, side: Side, price_pct: Decimal) -> Decimal {
        let levels = match side {
            Side::Buy => &self.bids,
            Side::Sell => &self.asks,
        };

        if levels.is_empty() {
            return Decimal::ZERO;
        }

        let initial_price = levels[0].price;
        let threshold = initial_price * (Decimal::ONE + price_pct);

        levels
            .iter()
            .filter(|l| match side {
                Side::Buy => l.price >= threshold,
                Side::Sell => l.price <= threshold,
            })
            .map(|l| l.size)
            .sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlippageResult {
    pub avg_price: Decimal,
    pub initial_price: Decimal,
    pub slippage_bps: u32,
    pub filled_size: Decimal,
    pub unfilled_size: Decimal,
    pub total_cost: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Opportunity {
    pub id: String,
    pub market_id: String,
    pub market_question: String,
    pub strategy: StrategyType,
    pub side: Side,
    pub token_id: String,
    pub outcome: String,
    pub entry_price: Decimal,
    pub expected_value: Decimal,
    pub profit_potential: Decimal,
    pub confidence: Decimal,
    pub recommended_size: Decimal,
    pub max_slippage_bps: u32,
    pub detected_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub metadata: OpportunityMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpportunityMetadata {
    pub yes_price: Decimal,
    pub no_price: Decimal,
    pub market_liquidity: Decimal,
    pub market_volume: Decimal,
    pub book_depth: Decimal,
    pub z_score: Option<Decimal>,
    pub crowd_sentiment: Option<Decimal>,
    pub spread_bps: Option<u32>,
    pub imbalance: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub token_id: String,
    pub price: Decimal,
    pub size: Decimal,
    pub side: Side,
    pub order_type: OrderType,
    pub expiration: i64,
    pub nonce: u64,
    pub fee_rate_bps: u32,
    pub signature_type: SignatureType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedOrder {
    pub order: Order,
    pub signature: String,
    pub maker: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trade {
    pub id: String,
    pub opportunity_id: String,
    pub order_id: String,
    pub market_id: String,
    pub market_question: String,
    pub token_id: String,
    pub outcome: String,
    pub side: Side,
    pub strategy: StrategyType,
    pub entry_price: Decimal,
    pub fill_price: Decimal,
    pub size: Decimal,
    pub cost: Decimal,
    pub fees: Decimal,
    pub slippage_bps: u32,
    pub profit_estimate: Decimal,
    pub status: TradeStatus,
    pub executed_at: DateTime<Utc>,
    pub execution_time_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeStatus {
    Pending,
    Executed,
    PartiallyFilled,
    Failed,
    Cancelled,
    Simulated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotStatus {
    pub running: bool,
    pub dry_run: bool,
    pub uptime_secs: u64,
    pub markets_scanned: u64,
    pub opportunities_detected: u64,
    pub trades_executed: u64,
    pub trades_successful: u64,
    pub total_profit: Decimal,
    pub circuit_breaker_active: bool,
    pub last_scan_at: Option<DateTime<Utc>>,
    pub last_trade_at: Option<DateTime<Utc>>,
}

impl Default for BotStatus {
    fn default() -> Self {
        Self {
            running: false,
            dry_run: true,
            uptime_secs: 0,
            markets_scanned: 0,
            opportunities_detected: 0,
            trades_executed: 0,
            trades_successful: 0,
            total_profit: Decimal::ZERO,
            circuit_breaker_active: false,
            last_scan_at: None,
            last_trade_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum WsMessage {
    #[serde(rename = "status")]
    Status(BotStatus),
    #[serde(rename = "opportunity")]
    Opportunity(Opportunity),
    #[serde(rename = "trade")]
    Trade(Trade),
    #[serde(rename = "notification")]
    Notification(TradeNotification),
    #[serde(rename = "error")]
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeNotification {
    pub event_type: String,
    pub execution_result: ExecutionResult,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    pub opportunity_id: String,
    pub opportunity_type: String,
    pub market_id: String,
    pub market_question: String,
    pub total_cost: String,
    pub total_filled: String,
    pub realized_profit: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub execution_time_ms: u64,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClobPriceUpdate {
    pub asset_id: Option<String>,
    pub price: Option<String>,
    pub size: Option<String>,
    pub side: Option<String>,
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClobTradeMessage {
    pub id: Option<String>,
    pub taker_order_id: Option<String>,
    pub market: Option<String>,
    pub asset_id: Option<String>,
    pub side: Option<String>,
    pub price: Option<String>,
    pub size: Option<String>,
    pub fee_rate_bps: Option<String>,
    pub timestamp: Option<String>,
    pub transaction_hash: Option<String>,
}
