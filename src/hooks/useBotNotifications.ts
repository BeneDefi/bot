"use client";

import { useEffect, useState, useCallback, useRef } from "react";

export interface ExecutionResult {
  opportunity_id: string;
  opportunity_type: string;
  market_id: string;
  market_question: string;
  total_cost: string;
  total_filled: string;
  realized_profit: string | null;
  status: string;
  error_message: string | null;
  execution_time_ms: number;
  timestamp: string;
}

export interface TradeNotification {
  event_type: string;
  execution_result: ExecutionResult;
  timestamp: string;
}

export interface BotStatus {
  running: boolean;
  dry_run: boolean;
  uptime_secs: number;
  markets_scanned: number;
  opportunities_detected: number;
  trades_executed: number;
  trades_successful: number;
  total_profit: string;
  circuit_breaker_active: boolean;
  last_scan_at: string | null;
  last_trade_at: string | null;
  is_running?: boolean;
  execution_enabled?: boolean;
  markets_monitored?: number;
  circuit_breaker_status?: string;
}

export interface Trade {
  id: string;
  opportunity_id: string;
  order_id: string;
  market_id: string;
  market_question: string;
  token_id: string;
  outcome: string;
  side: "BUY" | "SELL";
  strategy: string;
  entry_price: string;
  fill_price: string;
  size: string;
  cost: string;
  fees: string;
  slippage_bps: number;
  profit_estimate: string;
  status: string;
  executed_at: string;
  execution_time_ms: number;
}

export interface Opportunity {
  id: string;
  market_id: string;
  market_question: string;
  strategy: string;
  side: "BUY" | "SELL";
  token_id: string;
  outcome: string;
  entry_price: string;
  expected_value: string;
  profit_potential: string;
  confidence: string;
  recommended_size: string;
  max_slippage_bps: number;
  detected_at: string;
  expires_at: string | null;
}

export interface UseBotNotificationsReturn {
  isConnected: boolean;
  notifications: TradeNotification[];
  botStatus: BotStatus | null;
  error: string | null;
  reconnect: () => void;
  clearNotifications: () => void;
}

const BOT_WS_URL = process.env.NEXT_PUBLIC_BOT_WS_URL || "ws://localhost:3001/ws";
const BOT_STATUS_URL = process.env.NEXT_PUBLIC_BOT_STATUS_URL || "http://localhost:3001/status";

export function useBotNotifications(maxNotifications = 100): UseBotNotificationsReturn {
  const [isConnected, setIsConnected] = useState(false);
  const [notifications, setNotifications] = useState<TradeNotification[]>([]);
  const [botStatus, setBotStatus] = useState<BotStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  const wsRef = useRef<WebSocket | null>(null);
  const reconnectTimeoutRef = useRef<NodeJS.Timeout | null>(null);
  const reconnectAttemptsRef = useRef(0);

  const normalizeStatus = useCallback((status: any): BotStatus => {
    return {
      running: status.running ?? false,
      dry_run: status.dry_run ?? true,
      uptime_secs: status.uptime_secs ?? 0,
      markets_scanned: status.markets_scanned ?? 0,
      opportunities_detected: status.opportunities_detected ?? 0,
      trades_executed: status.trades_executed ?? 0,
      trades_successful: status.trades_successful ?? 0,
      total_profit: String(status.total_profit ?? "0"),
      circuit_breaker_active: status.circuit_breaker_active ?? false,
      last_scan_at: status.last_scan_at ?? null,
      last_trade_at: status.last_trade_at ?? null,
      is_running: status.running ?? false,
      execution_enabled: !status.dry_run,
      markets_monitored: status.markets_scanned ?? 0,
      circuit_breaker_status: status.circuit_breaker_active ? "Open" : "Closed",
    };
  }, []);

  const fetchStatus = useCallback(async () => {
    try {
      const response = await fetch(BOT_STATUS_URL);
      if (response.ok) {
        const data = await response.json();
        setBotStatus(normalizeStatus(data.bot_status));
      }
    } catch (e) {
      console.warn("Failed to fetch bot status:", e);
    }
  }, [normalizeStatus]);

  const connect = useCallback(() => {
    if (wsRef.current?.readyState === WebSocket.OPEN) {
      return;
    }

    try {
      const ws = new WebSocket(BOT_WS_URL);
      wsRef.current = ws;

      ws.onopen = () => {
        setIsConnected(true);
        setError(null);
        reconnectAttemptsRef.current = 0;
        fetchStatus();
      };

      ws.onmessage = (event) => {
        try {
          const msg = JSON.parse(event.data);

          switch (msg.type) {
            case "status":
              setBotStatus(normalizeStatus(msg.data));
              break;
            case "notification":
              setNotifications((prev) => {
                const updated = [msg.data, ...prev];
                return updated.slice(0, maxNotifications);
              });
              break;
            case "trade":
              const trade = msg.data as Trade;
              const notification: TradeNotification = {
                event_type: "TradeExecuted",
                execution_result: {
                  opportunity_id: trade.opportunity_id,
                  opportunity_type: trade.strategy,
                  market_id: trade.market_id,
                  market_question: trade.market_question,
                  total_cost: trade.cost,
                  total_filled: trade.size,
                  realized_profit: trade.profit_estimate,
                  status: trade.status === "executed" || trade.status === "simulated" ? "Success" : trade.status,
                  error_message: null,
                  execution_time_ms: trade.execution_time_ms,
                  timestamp: trade.executed_at,
                },
                timestamp: trade.executed_at,
              };
              setNotifications((prev) => {
                const updated = [notification, ...prev];
                return updated.slice(0, maxNotifications);
              });
              fetchStatus();
              break;
            case "opportunity":
              break;
            case "error":
              console.error("Bot error:", msg.data);
              setError(msg.data);
              break;
          }
        } catch (e) {
          console.error("Failed to parse WebSocket message:", e);
        }
      };

      ws.onerror = () => {
        setError("WebSocket connection error");
      };

      ws.onclose = () => {
        setIsConnected(false);
        wsRef.current = null;

        const backoff = Math.min(1000 * Math.pow(2, reconnectAttemptsRef.current), 30000);
        reconnectAttemptsRef.current++;

        reconnectTimeoutRef.current = setTimeout(() => {
          connect();
        }, backoff);
      };
    } catch (e) {
      setError(`Failed to connect: ${e}`);
    }
  }, [fetchStatus, maxNotifications, normalizeStatus]);

  const reconnect = useCallback(() => {
    if (wsRef.current) {
      wsRef.current.close();
    }
    reconnectAttemptsRef.current = 0;
    connect();
  }, [connect]);

  const clearNotifications = useCallback(() => {
    setNotifications([]);
  }, []);

  useEffect(() => {
    connect();
    const statusInterval = setInterval(fetchStatus, 30000);

    return () => {
      if (reconnectTimeoutRef.current) {
        clearTimeout(reconnectTimeoutRef.current);
      }
      if (wsRef.current) {
        wsRef.current.close();
      }
      clearInterval(statusInterval);
    };
  }, [connect, fetchStatus]);

  return {
    isConnected,
    notifications,
    botStatus,
    error,
    reconnect,
    clearNotifications,
  };
}
