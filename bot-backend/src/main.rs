mod clob_client;
mod config;
mod detection;
mod error;
mod execution;
mod notification;
mod signer;
mod types;

use crate::clob_client::ClobClient;
use crate::config::Config;
use crate::detection::DetectionEngine;
use crate::execution::ExecutionEngine;
use crate::notification::NotificationServer;
use crate::signer::OrderSigner;
use crate::types::WsMessage;

use anyhow::Result;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tracing::{debug, error, info, warn};
use tracing_subscriber::{fmt, EnvFilter};

#[derive(Debug, Deserialize)]
struct ClobMessage {
    #[serde(rename = "type")]
    msg_type: Option<String>,
    topic: Option<String>,
    data: Option<serde_json::Value>,
}

fn init_logging(log_level: &str) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(log_level));

    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(false)
        .with_file(true)
        .with_line_number(true)
        .init();
}

fn print_banner() {
    info!("╔══════════════════════════════════════════════════════════════╗");
    info!("║     POLYMARKET SOTA ARB BOT v3.5.0 - PRODUCTION GRADE       ║");
    info!("║     8 Strategies | Circuit Breaker | Slippage Protection    ║");
    info!("╚══════════════════════════════════════════════════════════════╝");
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv::dotenv().ok();

    let config = Config::from_env()?;
    init_logging(&config.log_level);

    print_banner();
    info!("");
    info!("Configuration:");
    info!("  - Execution Enabled: {}", config.enable_execution);
    info!("  - Dry Run Mode: {}", config.dry_run);
    info!("  - Min Profit Threshold: {} USDC", config.min_profit_threshold);
    info!("  - Max Slippage: {} bps", config.max_slippage_bps);
    info!("  - Max Position Size: {} USDC", config.max_position_size_usdc);
    info!("  - USDC per Trade: {} USDC", config.usdc_size_per_trade);
    info!("  - Circuit Breaker: {} failures / {}s window", 
          config.circuit_breaker_threshold, config.circuit_breaker_window_secs);
    info!("  - Notification Server Port: {}", config.notification_port);
    info!("");

    let notification_server = Arc::new(NotificationServer::new(config.clone()));
    let notifier = notification_server.clone();

    tokio::spawn(async move {
        if let Err(e) = notifier.start().await {
            error!("Notification server error: {}", e);
        }
    });

    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;

    let clob_client = Arc::new(ClobClient::new(config.clone())?);
    let order_signer = Arc::new(OrderSigner::new(&config)?);

    info!("Signer Address: {:?}", order_signer.signer_address());
    info!("Maker Address: {:?}", order_signer.maker_address());
    info!("");

    info!("Checking CLOB API health...");
    match clob_client.health_check() {
        Ok(true) => info!("CLOB API is healthy"),
        Ok(false) => warn!("CLOB API returned unhealthy status"),
        Err(e) => warn!("CLOB API health check failed: {}", e),
    }

    info!("Fetching active markets...");
    let markets = clob_client.fetch_markets().await?;
    info!("Loaded {} active markets", markets.len());

    notification_server.update_status(|s| {
        s.markets_scanned = markets.len() as u64;
        s.running = true;
        s.dry_run = config.dry_run;
    });

    let exec_engine = Arc::new(ExecutionEngine::new(
        config.clone(),
        clob_client.clone(),
        order_signer.clone(),
        notification_server.clone(),
    ));

    let detection_engine = Arc::new(RwLock::new(DetectionEngine::new(
        markets.clone(),
        config.clone(),
    )));

    for market in &markets {
        for token in &market.tokens {
            let mut eng = detection_engine.write().await;
            eng.update_price(&token.token_id, token.price);
        }
    }

    info!("Running initial opportunity scan...");
    {
        let mut eng = detection_engine.write().await;
        let ops = eng.detect_all_opportunities();

        if ops.is_empty() {
            info!("No immediate opportunities detected above threshold");
        } else {
            info!("Found {} opportunities:", ops.len());
            for op in &ops {
                info!(
                    "  [{}] {} | {} | Profit: ${:.4} | Confidence: {:.0}%",
                    op.strategy.display_name(),
                    truncate_str(&op.market_question, 40),
                    op.outcome,
                    op.profit_potential,
                    op.confidence * Decimal::from(100)
                );

                notification_server.broadcast(WsMessage::Opportunity(op.clone())).await;

                let exec_engine_clone = exec_engine.clone();
                let op_clone = op.clone();
                let notification_server_clone = notification_server.clone();
                tokio::spawn(async move {
                    match exec_engine_clone.execute_opportunity(&op_clone).await {
                        Ok(trade) => {
                            notification_server_clone.update_status(|s| {
                                s.trades_executed += 1;
                                s.trades_successful += 1;
                                s.total_profit += trade.profit_estimate;
                                s.last_trade_at = Some(Utc::now());
                            });
                        }
                        Err(e) => {
                            debug!("Execution skipped: {}", e);
                        }
                    }
                });
            }
        }

        notification_server.update_status(|s| {
            s.opportunities_detected = ops.len() as u64;
            if !ops.is_empty() {
                s.last_scan_at = Some(Utc::now());
            }
        });
    }

    info!("");
    info!("Starting real-time monitoring...");

    let ws_url = &config.clob_ws_url;

    let detection_clone = detection_engine.clone();
    let exec_engine_clone = exec_engine.clone();
    let notification_clone = notification_server.clone();
    let config_clone = config.clone();

    let ws_handle = tokio::spawn(async move {
        loop {
            info!("Connecting to Polymarket WebSocket: {}", ws_url);
            match connect_async(ws_url).await {
                Ok((ws_stream, _)) => {
                    info!("Connected to Polymarket WebSocket");
                    let (mut write, mut read) = ws_stream.split();

                    let eng = detection_clone.read().await;
                    let tokens: Vec<String> = eng
                        .get_markets()
                        .iter()
                        .flat_map(|m| m.tokens.iter().map(|t| t.token_id.clone()))
                        .take(200)
                        .collect();
                    drop(eng);

                    let sub = serde_json::json!({
                        "type": "subscribe",
                        "channel": "market",
                        "assets_ids": tokens
                    });

                    if let Err(e) = write.send(Message::Text(sub.to_string())).await {
                        error!("Failed to subscribe: {}", e);
                    } else {
                        info!("Subscribed to {} tokens", tokens.len());
                    }

                    while let Some(msg) = read.next().await {
                        match msg {
                            Ok(Message::Text(text)) => {
                                if let Ok(clob_msg) =
                                    serde_json::from_str::<ClobMessage>(&text)
                                {
                                    if let Some(data) = clob_msg.data {
                                        let mut eng = detection_clone.write().await;

                                        if let Some(price_str) =
                                            data.get("price").and_then(|v| v.as_str())
                                        {
                                            if let Some(token_id) =
                                                data.get("asset_id").and_then(|v| v.as_str())
                                            {
                                                if let Ok(price) = Decimal::from_str(price_str) {
                                                    eng.update_price(token_id, price);
                                                }
                                            }
                                        }

                                        let ops = eng.detect_all_opportunities();
                                        drop(eng);

                                        for op in ops {
                                            notification_clone
                                                .broadcast(WsMessage::Opportunity(op.clone()))
                                                .await;
                                            notification_clone.update_status(|s| {
                                                s.opportunities_detected += 1;
                                                s.last_scan_at = Some(Utc::now());
                                            });

                                            let exec_clone = exec_engine_clone.clone();
                                            let notifier_clone = notification_clone.clone();
                                            tokio::spawn(async move {
                                                match exec_clone.execute_opportunity(&op).await {
                                                    Ok(trade) => {
                                                        notifier_clone.update_status(|s| {
                                                            s.trades_executed += 1;
                                                            s.trades_successful += 1;
                                                            s.total_profit += trade.profit_estimate;
                                                            s.last_trade_at = Some(Utc::now());
                                                        });
                                                    }
                                                    Err(e) => {
                                                        debug!("WS execution skipped: {}", e);
                                                    }
                                                }
                                            });
                                        }
                                    }
                                }
                            }
                            Ok(Message::Close(_)) => {
                                warn!("WebSocket connection closed");
                                break;
                            }
                            Ok(Message::Ping(data)) => {
                                let _ = write.send(Message::Pong(data)).await;
                            }
                            Err(e) => {
                                error!("WebSocket error: {}", e);
                                break;
                            }
                            _ => {}
                        }
                    }
                }
                Err(e) => {
                    error!("Failed to connect to WebSocket: {}", e);
                }
            }

            info!("Reconnecting WebSocket in 5 seconds...");
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
        }
    });

    let polling_handle = tokio::spawn({
        let detection_engine = detection_engine.clone();
        let exec_engine = exec_engine.clone();
        let clob_client = clob_client.clone();
        let notification_server = notification_server.clone();
        let config = config.clone();

        async move {
            let mut interval =
                tokio::time::interval(tokio::time::Duration::from_secs(60));

            loop {
                interval.tick().await;
                info!("Running periodic market refresh...");

                match clob_client.fetch_markets().await {
                    Ok(markets) => {
                        let mut eng = detection_engine.write().await;
                        eng.update_markets(markets.clone());

                        for market in &markets {
                            for token in &market.tokens {
                                eng.update_price(&token.token_id, token.price);
                            }
                        }

                        let ops = eng.detect_all_opportunities();
                        drop(eng);

                        notification_server.update_status(|s| {
                            s.markets_scanned = markets.len() as u64;
                            s.last_scan_at = Some(Utc::now());
                            s.circuit_breaker_active = exec_engine.is_circuit_breaker_open();
                        });

                        for op in ops {
                            let exec_clone = exec_engine.clone();
                            let notifier_clone = notification_server.clone();
                            tokio::spawn(async move {
                                if let Ok(trade) = exec_clone.execute_opportunity(&op).await {
                                    notifier_clone.update_status(|s| {
                                        s.trades_executed += 1;
                                        s.trades_successful += 1;
                                        s.total_profit += trade.profit_estimate;
                                        s.last_trade_at = Some(Utc::now());
                                    });
                                }
                            });
                        }
                    }
                    Err(e) => {
                        warn!("Failed to refresh markets: {}", e);
                    }
                }
            }
        }
    });

    tokio::select! {
        _ = ws_handle => {
            error!("WebSocket handler exited unexpectedly");
        }
        _ = polling_handle => {
            error!("Polling handler exited unexpectedly");
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Shutdown signal received, closing bot...");
        }
    }

    notification_server.update_status(|s| s.running = false);

    let (executed, successful, failed, profit, avg_time) = exec_engine.get_stats();
    info!("");
    info!("═══════════════════════════════════════════════════════════════");
    info!("                     SESSION SUMMARY                           ");
    info!("═══════════════════════════════════════════════════════════════");
    info!("  Total Executed:    {}", executed);
    info!("  Successful:        {}", successful);
    info!("  Failed:            {}", failed);
    info!("  Total Profit:      ${:.4}", profit);
    info!("  Avg Execution:     {:.2}ms", avg_time);
    info!("═══════════════════════════════════════════════════════════════");
    info!("");
    info!("Bot shutdown complete.");
    Ok(())
}

fn truncate_str(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len.saturating_sub(3)])
    }
}
