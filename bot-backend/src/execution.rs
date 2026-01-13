use crate::clob_client::ClobClient;
use crate::config::Config;
use crate::error::{BotError, BotResult};
use crate::notification::NotificationServer;
use crate::signer::OrderSigner;
use crate::types::{
    Opportunity, OrderBook, OrderType, Side, Trade, TradeStatus, WsMessage,
};
use chrono::Utc;
use parking_lot::RwLock;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tracing::{debug, error, info, instrument, warn};
use uuid::Uuid;

const MAX_CONCURRENT_ORDERS: usize = 3;
const FEE_RATE_BPS: Decimal = dec!(0.001);

pub struct ExecutionEngine {
    config: Config,
    clob_client: Arc<ClobClient>,
    order_signer: Arc<OrderSigner>,
    notification_server: Arc<NotificationServer>,
    circuit_breaker: CircuitBreaker,
    active_orders: Arc<RwLock<Vec<String>>>,
    execution_stats: Arc<RwLock<ExecutionStats>>,
}

#[derive(Debug, Default)]
struct ExecutionStats {
    total_executed: u64,
    total_successful: u64,
    total_failed: u64,
    total_simulated: u64,
    total_profit: Decimal,
    total_fees: Decimal,
    avg_execution_time_ms: f64,
    execution_times: VecDeque<u64>,
    last_execution_time: Option<chrono::DateTime<Utc>>,
}

impl ExecutionStats {
    fn record_execution_time(&mut self, time_ms: u64) {
        self.execution_times.push_back(time_ms);
        if self.execution_times.len() > 100 {
            self.execution_times.pop_front();
        }
        let sum: u64 = self.execution_times.iter().sum();
        self.avg_execution_time_ms = sum as f64 / self.execution_times.len() as f64;
    }
}

struct CircuitBreaker {
    failure_count: AtomicU32,
    failure_window: RwLock<VecDeque<Instant>>,
    is_open: AtomicBool,
    threshold: u32,
    window_secs: u64,
    cooldown_secs: u64,
    last_opened: RwLock<Option<Instant>>,
}

impl CircuitBreaker {
    fn new(threshold: u32, window_secs: u64, cooldown_secs: u64) -> Self {
        Self {
            failure_count: AtomicU32::new(0),
            failure_window: RwLock::new(VecDeque::new()),
            is_open: AtomicBool::new(false),
            threshold,
            window_secs,
            cooldown_secs,
            last_opened: RwLock::new(None),
        }
    }

    fn record_failure(&self) {
        let now = Instant::now();
        let mut window = self.failure_window.write();

        while let Some(front) = window.front() {
            if now.duration_since(*front).as_secs() > self.window_secs {
                window.pop_front();
            } else {
                break;
            }
        }

        window.push_back(now);
        let count = window.len() as u32;
        self.failure_count.store(count, Ordering::SeqCst);

        if count >= self.threshold {
            self.is_open.store(true, Ordering::SeqCst);
            *self.last_opened.write() = Some(now);
            warn!(
                failures = count,
                threshold = self.threshold,
                cooldown_secs = self.cooldown_secs,
                "Circuit breaker OPENED - halting executions"
            );
        }
    }

    fn record_success(&self) {
        let count = self.failure_count.load(Ordering::SeqCst);
        if count > 0 {
            self.failure_count.fetch_sub(1, Ordering::SeqCst);
        }
    }

    fn is_open(&self) -> bool {
        if !self.is_open.load(Ordering::SeqCst) {
            return false;
        }

        if let Some(last_opened) = *self.last_opened.read() {
            if last_opened.elapsed().as_secs() >= self.cooldown_secs {
                self.is_open.store(false, Ordering::SeqCst);
                self.failure_count.store(0, Ordering::SeqCst);
                self.failure_window.write().clear();
                info!("Circuit breaker CLOSED (cooldown elapsed)");
                return false;
            }
        }

        true
    }

    fn failure_count(&self) -> u32 {
        self.failure_count.load(Ordering::SeqCst)
    }
}

impl ExecutionEngine {
    pub fn new(
        config: Config,
        clob_client: Arc<ClobClient>,
        order_signer: Arc<OrderSigner>,
        notification_server: Arc<NotificationServer>,
    ) -> Self {
        let circuit_breaker = CircuitBreaker::new(
            config.circuit_breaker_threshold,
            config.circuit_breaker_window_secs,
            config.circuit_breaker_cooldown_secs,
        );

        Self {
            config,
            clob_client,
            order_signer,
            notification_server,
            circuit_breaker,
            active_orders: Arc::new(RwLock::new(Vec::new())),
            execution_stats: Arc::new(RwLock::new(ExecutionStats::default())),
        }
    }

    pub async fn execute_opportunity(&self, opportunity: &Opportunity) -> BotResult<Trade> {
        let order_book = self.clob_client.get_order_book(&opportunity.token_id).await?;
        self.execute(opportunity, &order_book).await
    }

    #[instrument(skip(self, opportunity, order_book), fields(
        opp_id = %opportunity.id,
        strategy = ?opportunity.strategy,
        token_id = %opportunity.token_id,
        profit = %opportunity.profit_potential
    ))]
    pub async fn execute(
        &self,
        opportunity: &Opportunity,
        order_book: &OrderBook,
    ) -> BotResult<Trade> {
        if self.circuit_breaker.is_open() {
            return Err(BotError::CircuitBreaker {
                reason: format!(
                    "Circuit breaker is OPEN ({} failures in window)",
                    self.circuit_breaker.failure_count()
                ),
            });
        }

        let active_count = self.active_orders.read().len();
        if active_count >= self.config.max_concurrent_orders {
            return Err(BotError::Internal(format!(
                "Max concurrent orders reached ({}/{})",
                active_count, self.config.max_concurrent_orders
            )));
        }

        let start_time = Instant::now();

        self.verify_opportunity(opportunity)?;

        let slippage_result = self.verify_slippage(opportunity, order_book)?;

        info!(
            avg_price = %slippage_result.avg_price,
            slippage_bps = slippage_result.slippage_bps,
            filled_size = %slippage_result.filled_size,
            "Slippage verification passed"
        );

        let actual_size = slippage_result
            .filled_size
            .min(opportunity.recommended_size)
            .min(self.config.max_position_size_usdc / slippage_result.avg_price);

        let actual_price = slippage_result.avg_price;

        if !self.config.enable_execution || self.config.dry_run {
            return self.simulate_execution(opportunity, actual_price, actual_size, start_time);
        }

        let order = self.order_signer.create_order(
            opportunity.token_id.clone(),
            actual_price,
            actual_size,
            opportunity.side,
            OrderType::ImmediateOrCancel,
            Some(Utc::now().timestamp() + self.config.order_expiration_secs),
        );

        let signed_order = self.order_signer.sign_order(&order).await?;

        self.active_orders.write().push(opportunity.id.clone());

        let result = tokio::time::timeout(
            std::time::Duration::from_millis(self.config.execution_timeout_ms),
            self.clob_client.submit_order(&signed_order),
        )
        .await;

        self.active_orders
            .write()
            .retain(|id| id != &opportunity.id);

        let order_id = match result {
            Ok(Ok(id)) => {
                self.circuit_breaker.record_success();
                id
            }
            Ok(Err(e)) => {
                self.circuit_breaker.record_failure();
                error!(error = %e, "Order submission failed");
                return Err(e);
            }
            Err(_) => {
                self.circuit_breaker.record_failure();
                return Err(BotError::Timeout {
                    operation: "submit_order".into(),
                    timeout_ms: self.config.execution_timeout_ms,
                });
            }
        };

        let execution_time_ms = start_time.elapsed().as_millis() as u64;
        let fees = actual_size * actual_price * FEE_RATE_BPS;
        let profit_estimate = opportunity.profit_potential * actual_size - fees;

        let trade = Trade {
            id: Uuid::new_v4().to_string(),
            opportunity_id: opportunity.id.clone(),
            order_id,
            market_id: opportunity.market_id.clone(),
            market_question: opportunity.market_question.clone(),
            token_id: opportunity.token_id.clone(),
            outcome: opportunity.outcome.clone(),
            side: opportunity.side,
            strategy: opportunity.strategy,
            entry_price: opportunity.entry_price,
            fill_price: actual_price,
            size: actual_size,
            cost: actual_size * actual_price,
            fees,
            slippage_bps: slippage_result.slippage_bps,
            profit_estimate,
            status: TradeStatus::Executed,
            executed_at: Utc::now(),
            execution_time_ms,
        };

        self.update_stats(&trade);

        self.notification_server
            .broadcast(WsMessage::Trade(trade.clone()))
            .await;

        info!(
            trade_id = %trade.id,
            order_id = %trade.order_id,
            profit = %trade.profit_estimate,
            execution_ms = execution_time_ms,
            "Trade executed successfully"
        );

        Ok(trade)
    }

    fn verify_opportunity(&self, opportunity: &Opportunity) -> BotResult<()> {
        if let Some(expires_at) = opportunity.expires_at {
            if Utc::now() > expires_at {
                return Err(BotError::OpportunityExpired {
                    detected_at: opportunity.detected_at.to_string(),
                    expires_at: expires_at.to_string(),
                });
            }
        }

        if opportunity.profit_potential < self.config.min_profit_threshold {
            return Err(BotError::Internal(format!(
                "Profit potential {} below threshold {}",
                opportunity.profit_potential, self.config.min_profit_threshold
            )));
        }

        if opportunity.recommended_size <= Decimal::ZERO {
            return Err(BotError::Internal("Invalid recommended size".into()));
        }

        Ok(())
    }

    fn verify_slippage(
        &self,
        opportunity: &Opportunity,
        order_book: &OrderBook,
    ) -> BotResult<SlippageVerification> {
        let slippage_result = order_book
            .calculate_slippage(opportunity.side, opportunity.recommended_size)
            .ok_or_else(|| BotError::InsufficientLiquidity {
                available: "0".into(),
                required: opportunity.recommended_size.to_string(),
            })?;

        let max_slippage = opportunity
            .max_slippage_bps
            .min(self.config.max_slippage_bps);

        if slippage_result.slippage_bps > max_slippage {
            return Err(BotError::SlippageExceeded {
                expected: max_slippage,
                actual: slippage_result.slippage_bps,
            });
        }

        if slippage_result.filled_size < opportunity.recommended_size * dec!(0.5) {
            return Err(BotError::InsufficientLiquidity {
                available: slippage_result.filled_size.to_string(),
                required: opportunity.recommended_size.to_string(),
            });
        }

        Ok(SlippageVerification {
            avg_price: slippage_result.avg_price,
            slippage_bps: slippage_result.slippage_bps,
            filled_size: slippage_result.filled_size,
            total_cost: slippage_result.total_cost,
        })
    }

    fn simulate_execution(
        &self,
        opportunity: &Opportunity,
        price: Decimal,
        size: Decimal,
        start_time: Instant,
    ) -> BotResult<Trade> {
        let execution_time_ms = start_time.elapsed().as_millis() as u64;
        let fees = size * price * FEE_RATE_BPS;
        let profit_estimate = opportunity.profit_potential * size - fees;

        let trade = Trade {
            id: Uuid::new_v4().to_string(),
            opportunity_id: opportunity.id.clone(),
            order_id: format!("SIM_{}", Uuid::new_v4()),
            market_id: opportunity.market_id.clone(),
            market_question: opportunity.market_question.clone(),
            token_id: opportunity.token_id.clone(),
            outcome: opportunity.outcome.clone(),
            side: opportunity.side,
            strategy: opportunity.strategy,
            entry_price: opportunity.entry_price,
            fill_price: price,
            size,
            cost: size * price,
            fees,
            slippage_bps: 0,
            profit_estimate,
            status: TradeStatus::Simulated,
            executed_at: Utc::now(),
            execution_time_ms,
        };

        info!(
            trade_id = %trade.id,
            strategy = ?trade.strategy,
            profit = %trade.profit_estimate,
            "[SIMULATION] Trade simulated"
        );

        self.update_stats(&trade);

        Ok(trade)
    }

    fn update_stats(&self, trade: &Trade) {
        let mut stats = self.execution_stats.write();
        stats.total_executed += 1;
        stats.record_execution_time(trade.execution_time_ms);

        match trade.status {
            TradeStatus::Executed | TradeStatus::PartiallyFilled => {
                stats.total_successful += 1;
                stats.total_profit += trade.profit_estimate;
            }
            TradeStatus::Simulated => {
                stats.total_simulated += 1;
                stats.total_profit += trade.profit_estimate;
            }
            TradeStatus::Failed | TradeStatus::Cancelled => {
                stats.total_failed += 1;
            }
            _ => {}
        }

        stats.total_fees += trade.fees;
        stats.last_execution_time = Some(trade.executed_at);
    }

    pub fn get_stats(&self) -> (u64, u64, u64, Decimal, f64) {
        let stats = self.execution_stats.read();
        (
            stats.total_executed,
            stats.total_successful,
            stats.total_failed,
            stats.total_profit,
            stats.avg_execution_time_ms,
        )
    }

    pub fn is_circuit_breaker_open(&self) -> bool {
        self.circuit_breaker.is_open()
    }
}

struct SlippageVerification {
    avg_price: Decimal,
    slippage_bps: u32,
    filled_size: Decimal,
    total_cost: Decimal,
}
