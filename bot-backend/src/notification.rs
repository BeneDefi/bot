use crate::config::Config;
use crate::types::{BotStatus, WsMessage};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::{IntoResponse, Json},
    routing::get,
    Router,
};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use parking_lot::RwLock;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::{error, info, warn};

pub struct NotificationServer {
    config: Config,
    tx: broadcast::Sender<WsMessage>,
    bot_status: Arc<RwLock<BotStatus>>,
    start_time: Instant,
    connected_clients: Arc<RwLock<HashSet<String>>>,
}

#[derive(Clone)]
struct AppState {
    tx: broadcast::Sender<WsMessage>,
    bot_status: Arc<RwLock<BotStatus>>,
    start_time: Instant,
    connected_clients: Arc<RwLock<HashSet<String>>>,
}

#[derive(Serialize)]
struct StatusResponse {
    bot_status: BotStatus,
    server_uptime_secs: u64,
    connected_clients: usize,
}

impl NotificationServer {
    pub fn new(config: Config) -> Self {
        let (tx, _) = broadcast::channel(1000);
        let bot_status = Arc::new(RwLock::new(BotStatus {
            running: false,
            dry_run: config.dry_run,
            uptime_secs: 0,
            markets_scanned: 0,
            opportunities_detected: 0,
            trades_executed: 0,
            trades_successful: 0,
            total_profit: Decimal::ZERO,
            circuit_breaker_active: false,
            last_scan_at: None,
            last_trade_at: None,
        }));

        Self {
            config,
            tx,
            bot_status,
            start_time: Instant::now(),
            connected_clients: Arc::new(RwLock::new(HashSet::new())),
        }
    }

    pub fn update_status<F>(&self, update_fn: F)
    where
        F: FnOnce(&mut BotStatus),
    {
        let mut status = self.bot_status.write();
        status.uptime_secs = self.start_time.elapsed().as_secs();
        update_fn(&mut status);

        let _ = self.tx.send(WsMessage::Status(status.clone()));
    }

    pub async fn broadcast(&self, message: WsMessage) {
        if let Err(e) = self.tx.send(message) {
            warn!("Failed to broadcast message: {}", e);
        }
    }

    pub fn get_status(&self) -> BotStatus {
        let mut status = self.bot_status.read().clone();
        status.uptime_secs = self.start_time.elapsed().as_secs();
        status
    }

    pub fn connected_client_count(&self) -> usize {
        self.connected_clients.read().len()
    }

    pub async fn start(&self) -> anyhow::Result<()> {
        let state = AppState {
            tx: self.tx.clone(),
            bot_status: self.bot_status.clone(),
            start_time: self.start_time,
            connected_clients: self.connected_clients.clone(),
        };

        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);

        let app = Router::new()
            .route("/status", get(status_handler))
            .route("/health", get(health_handler))
            .route("/ws", get(websocket_handler))
            .layer(cors)
            .layer(TraceLayer::new_for_http())
            .with_state(state);

        let addr = SocketAddr::from(([0, 0, 0, 0], self.config.notification_port));
        info!("Notification server starting on {}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;

        Ok(())
    }
}

async fn status_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut bot_status = state.bot_status.read().clone();
    bot_status.uptime_secs = state.start_time.elapsed().as_secs();

    Json(StatusResponse {
        bot_status,
        server_uptime_secs: state.start_time.elapsed().as_secs(),
        connected_clients: state.connected_clients.read().len(),
    })
}

async fn health_handler() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "healthy",
        "timestamp": Utc::now().to_rfc3339()
    }))
}

async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let client_id = uuid::Uuid::new_v4().to_string();
    state.connected_clients.write().insert(client_id.clone());

    info!(client_id = %client_id, "WebSocket client connected");

    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.tx.subscribe();

    let mut status = state.bot_status.read().clone();
    status.uptime_secs = state.start_time.elapsed().as_secs();
    if let Ok(msg) = serde_json::to_string(&WsMessage::Status(status)) {
        let _ = sender.send(Message::Text(msg)).await;
    }

    let client_id_clone = client_id.clone();
    let send_task = tokio::spawn(async move {
        while let Ok(msg_obj) = rx.recv().await {
            let msg = match serde_json::to_string(&msg_obj) {
                Ok(json) => Message::Text(json),
                Err(_) => continue,
            };

            if sender.send(msg).await.is_err() {
                break;
            }
        }
    });

    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            match msg {
                Message::Close(_) => break,
                Message::Ping(data) => {
                    // Pong will be handled automatically by axum
                }
                Message::Text(text) => {
                    // Handle incoming messages if needed
                    if text == "ping" {
                        // Client heartbeat
                    }
                }
                _ => {}
            }
        }
    });

    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }

    state.connected_clients.write().remove(&client_id);
    info!(client_id = %client_id, "WebSocket client disconnected");
}
