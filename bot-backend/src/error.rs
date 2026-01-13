use thiserror::Error;

#[derive(Error, Debug)]
pub enum BotError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("Signing error: {0}")]
    Signing(String),

    #[error("API error: {code} - {message}")]
    Api { code: u16, message: String },

    #[error("Rate limited: retry after {retry_after_ms}ms")]
    RateLimited { retry_after_ms: u64 },

    #[error("Order rejected: {reason}")]
    OrderRejected { reason: String },

    #[error("Insufficient liquidity: available={available}, required={required}")]
    InsufficientLiquidity { available: String, required: String },

    #[error("Slippage exceeded: expected={expected}bps, actual={actual}bps")]
    SlippageExceeded { expected: u32, actual: u32 },

    #[error("Circuit breaker triggered: {reason}")]
    CircuitBreaker { reason: String },

    #[error("Timeout: {operation} took longer than {timeout_ms}ms")]
    Timeout { operation: String, timeout_ms: u64 },

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("WebSocket error: {0}")]
    WebSocket(String),

    #[error("Order expired: {order_id}")]
    OrderExpired { order_id: String },

    #[error("Opportunity expired: detected_at={detected_at}, expires_at={expires_at}")]
    OpportunityExpired {
        detected_at: String,
        expires_at: String,
    },

    #[error("Position limit exceeded: current={current}, max={max}")]
    PositionLimitExceeded { current: String, max: String },

    #[error("Insufficient balance: required={required}, available={available}")]
    InsufficientBalance { required: String, available: String },

    #[error("Market closed: {market_id}")]
    MarketClosed { market_id: String },

    #[error("Invalid token: {token_id}")]
    InvalidToken { token_id: String },

    #[error("Execution failed: {reason}")]
    ExecutionFailed { reason: String },

    #[error("Internal error: {0}")]
    Internal(String),
}

pub type BotResult<T> = Result<T, BotError>;

impl BotError {
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            BotError::Network(_)
                | BotError::RateLimited { .. }
                | BotError::Timeout { .. }
                | BotError::WebSocket(_)
                | BotError::Api { code: 500..=599, .. }
                | BotError::Api { code: 429, .. }
        )
    }

    pub fn suggested_retry_delay_ms(&self) -> Option<u64> {
        match self {
            BotError::RateLimited { retry_after_ms } => Some(*retry_after_ms),
            BotError::Network(_) => Some(1000),
            BotError::Timeout { .. } => Some(2000),
            BotError::WebSocket(_) => Some(5000),
            BotError::Api { code: 429, .. } => Some(1000),
            BotError::Api { code: 500..=599, .. } => Some(500),
            _ => None,
        }
    }

    pub fn error_code(&self) -> &'static str {
        match self {
            BotError::Config(_) => "CONFIG_ERROR",
            BotError::Network(_) => "NETWORK_ERROR",
            BotError::Signing(_) => "SIGNING_ERROR",
            BotError::Api { .. } => "API_ERROR",
            BotError::RateLimited { .. } => "RATE_LIMITED",
            BotError::OrderRejected { .. } => "ORDER_REJECTED",
            BotError::InsufficientLiquidity { .. } => "INSUFFICIENT_LIQUIDITY",
            BotError::SlippageExceeded { .. } => "SLIPPAGE_EXCEEDED",
            BotError::CircuitBreaker { .. } => "CIRCUIT_BREAKER",
            BotError::Timeout { .. } => "TIMEOUT",
            BotError::Serialization(_) => "SERIALIZATION_ERROR",
            BotError::WebSocket(_) => "WEBSOCKET_ERROR",
            BotError::OrderExpired { .. } => "ORDER_EXPIRED",
            BotError::OpportunityExpired { .. } => "OPPORTUNITY_EXPIRED",
            BotError::PositionLimitExceeded { .. } => "POSITION_LIMIT_EXCEEDED",
            BotError::InsufficientBalance { .. } => "INSUFFICIENT_BALANCE",
            BotError::MarketClosed { .. } => "MARKET_CLOSED",
            BotError::InvalidToken { .. } => "INVALID_TOKEN",
            BotError::ExecutionFailed { .. } => "EXECUTION_FAILED",
            BotError::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn is_permanent(&self) -> bool {
        matches!(
            self,
            BotError::Config(_)
                | BotError::Signing(_)
                | BotError::OrderRejected { .. }
                | BotError::MarketClosed { .. }
                | BotError::InvalidToken { .. }
                | BotError::InsufficientBalance { .. }
        )
    }
}
