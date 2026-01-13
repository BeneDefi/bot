"use client";

import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useBotNotifications, TradeNotification, BotStatus } from "@/hooks/useBotNotifications";
import { 
  Activity, 
  CheckCircle2, 
  XCircle, 
  AlertTriangle, 
  Wifi, 
  WifiOff,
  TrendingUp,
  Clock,
  Zap,
  DollarSign,
  BarChart3,
  Shield
} from "lucide-react";

function formatUptime(seconds: number): string {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const secs = seconds % 60;
  
  if (hours > 0) {
    return `${hours}h ${minutes}m`;
  }
  if (minutes > 0) {
    return `${minutes}m ${secs}s`;
  }
  return `${secs}s`;
}

function StatusBadge({ status }: { status: string }) {
  const getStatusColor = () => {
    switch (status) {
      case "Success":
      case "Filled":
        return "bg-emerald-500/20 text-emerald-400 border-emerald-500/30";
      case "PartialSuccess":
      case "PartiallyFilled":
        return "bg-yellow-500/20 text-yellow-400 border-yellow-500/30";
      case "Failed":
      case "Rejected":
      case "Timeout":
        return "bg-red-500/20 text-red-400 border-red-500/30";
      case "Skipped":
        return "bg-zinc-500/20 text-zinc-400 border-zinc-500/30";
      case "CircuitBreakerTripped":
        return "bg-orange-500/20 text-orange-400 border-orange-500/30";
      default:
        return "bg-blue-500/20 text-blue-400 border-blue-500/30";
    }
  };

  return (
    <span className={`text-[9px] px-1.5 py-0.5 rounded border font-bold uppercase ${getStatusColor()}`}>
      {status.replace(/([A-Z])/g, ' $1').trim()}
    </span>
  );
}

function NotificationItem({ notification }: { notification: TradeNotification }) {
  const result = notification.execution_result;
  const isSuccess = result.status === "Success" || result.status === "PartialSuccess";
  
  const Icon = isSuccess ? CheckCircle2 : 
    result.status === "Skipped" ? Clock : 
    result.status === "CircuitBreakerTripped" ? Shield : XCircle;
  
  const iconColor = isSuccess ? "text-emerald-400" : 
    result.status === "Skipped" ? "text-zinc-500" :
    result.status === "CircuitBreakerTripped" ? "text-orange-400" : "text-red-400";

  return (
    <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50 hover:border-zinc-700/50 transition-colors">
      <div className="flex items-start gap-2">
        <Icon className={`w-3.5 h-3.5 mt-0.5 ${iconColor}`} />
        <div className="flex-1 min-w-0">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[10px] font-bold text-zinc-300 truncate">
              {result.opportunity_type.replace(/_/g, ' ')}
            </span>
            <StatusBadge status={result.status} />
          </div>
          <p className="text-[9px] text-zinc-500 truncate mt-0.5">
            {result.market_question}
          </p>
          <div className="flex items-center gap-3 mt-1">
            {result.realized_profit && (
              <span className={`text-[9px] font-mono ${
                parseFloat(result.realized_profit) > 0 ? 'text-emerald-400' : 'text-red-400'
              }`}>
                {parseFloat(result.realized_profit) > 0 ? '+' : ''}${parseFloat(result.realized_profit).toFixed(4)}
              </span>
            )}
            {result.total_filled && parseFloat(result.total_filled) > 0 && (
              <span className="text-[9px] text-zinc-600">
                Filled: ${parseFloat(result.total_filled).toFixed(2)}
              </span>
            )}
            <span className="text-[8px] text-zinc-700 ml-auto">
              {result.execution_time_ms}ms
            </span>
          </div>
          {result.error_message && (
            <p className="text-[8px] text-red-400/70 mt-1 truncate">
              {result.error_message}
            </p>
          )}
        </div>
      </div>
    </div>
  );
}

function BotStatusPanel({ status, isConnected }: { status: BotStatus | null; isConnected: boolean }) {
  if (!status) {
    return (
      <div className="p-3 rounded-lg bg-zinc-900/30 border border-zinc-800/50">
        <div className="flex items-center gap-2">
          {isConnected ? (
            <Wifi className="w-3.5 h-3.5 text-emerald-400 animate-pulse" />
          ) : (
            <WifiOff className="w-3.5 h-3.5 text-zinc-600" />
          )}
          <span className="text-[10px] text-zinc-500">
            {isConnected ? "Connecting to bot..." : "Bot offline"}
          </span>
        </div>
      </div>
    );
  }

  const circuitBreakerColor = status.circuit_breaker_status === "Closed" 
    ? "text-emerald-400" 
    : status.circuit_breaker_status === "Open" 
      ? "text-red-400" 
      : "text-yellow-400";

  return (
    <div className="space-y-2">
      <div className="grid grid-cols-2 gap-2">
        <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50">
          <div className="flex items-center gap-1.5">
            <Activity className="w-3 h-3 text-blue-400" />
            <span className="text-[9px] text-zinc-500">Status</span>
          </div>
          <div className="flex items-center gap-1.5 mt-1">
            <div className={`w-1.5 h-1.5 rounded-full ${status.is_running ? 'bg-emerald-400 animate-pulse' : 'bg-red-400'}`} />
            <span className="text-[10px] font-bold text-zinc-300">
              {status.is_running ? "Running" : "Stopped"}
            </span>
          </div>
        </div>
        
        <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50">
          <div className="flex items-center gap-1.5">
            <Zap className="w-3 h-3 text-yellow-400" />
            <span className="text-[9px] text-zinc-500">Execution</span>
          </div>
          <span className={`text-[10px] font-bold ${status.execution_enabled ? 'text-emerald-400' : 'text-zinc-500'}`}>
            {status.execution_enabled ? "Enabled" : "Disabled"}
          </span>
        </div>

        <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50">
          <div className="flex items-center gap-1.5">
            <BarChart3 className="w-3 h-3 text-cyan-400" />
            <span className="text-[9px] text-zinc-500">Markets</span>
          </div>
          <span className="text-[10px] font-bold text-zinc-300">{status.markets_monitored}</span>
        </div>

        <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50">
          <div className="flex items-center gap-1.5">
            <Clock className="w-3 h-3 text-violet-400" />
            <span className="text-[9px] text-zinc-500">Uptime</span>
          </div>
          <span className="text-[10px] font-bold text-zinc-300">{formatUptime(status.uptime_secs)}</span>
        </div>
      </div>

      <div className="grid grid-cols-3 gap-2">
        <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50 text-center">
          <span className="text-[9px] text-zinc-500 block">Detected</span>
          <span className="text-sm font-black text-blue-400">{status.opportunities_detected}</span>
        </div>
        <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50 text-center">
          <span className="text-[9px] text-zinc-500 block">Executed</span>
          <span className="text-sm font-black text-yellow-400">{status.trades_executed}</span>
        </div>
        <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50 text-center">
          <span className="text-[9px] text-zinc-500 block">Success</span>
          <span className="text-sm font-black text-emerald-400">{status.trades_successful}</span>
        </div>
      </div>

      <div className="p-2 rounded-md bg-emerald-500/5 border border-emerald-500/10">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-1.5">
            <DollarSign className="w-3 h-3 text-emerald-400" />
            <span className="text-[9px] text-zinc-500">Total Profit</span>
          </div>
          <span className={`text-sm font-black ${
            parseFloat(status.total_profit) >= 0 ? 'text-emerald-400' : 'text-red-400'
          }`}>
            ${parseFloat(status.total_profit).toFixed(4)}
          </span>
        </div>
      </div>

      <div className="p-2 rounded-md bg-zinc-900/50 border border-zinc-800/50">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-1.5">
            <Shield className={`w-3 h-3 ${circuitBreakerColor}`} />
            <span className="text-[9px] text-zinc-500">Circuit Breaker</span>
          </div>
          <span className={`text-[10px] font-bold ${circuitBreakerColor}`}>
            {status.circuit_breaker_status}
          </span>
        </div>
      </div>
    </div>
  );
}

export function ExecutionFeed() {
  const { isConnected, notifications, botStatus, error, reconnect, clearNotifications } = useBotNotifications();

  return (
    <Card className="bg-zinc-900/30 border-zinc-800/50 backdrop-blur-sm">
      <CardHeader className="border-b border-zinc-800/50 py-2.5 px-4">
        <div className="flex items-center justify-between">
          <CardTitle className="text-[10px] font-black flex items-center gap-2 text-zinc-400 uppercase tracking-wider">
            <TrendingUp className="w-3 h-3 text-emerald-500" />
            Execution Feed
          </CardTitle>
          <div className="flex items-center gap-2">
            {notifications.length > 0 && (
              <button 
                onClick={clearNotifications}
                className="text-[8px] text-zinc-600 hover:text-zinc-400 transition-colors"
              >
                Clear
              </button>
            )}
            <div className="flex items-center gap-1">
              {isConnected ? (
                <Wifi className="w-3 h-3 text-emerald-400" />
              ) : (
                <button onClick={reconnect} className="flex items-center gap-1 text-zinc-500 hover:text-zinc-300">
                  <WifiOff className="w-3 h-3" />
                </button>
              )}
              <span className={`text-[8px] ${isConnected ? 'text-emerald-400' : 'text-zinc-600'}`}>
                {isConnected ? "Live" : "Offline"}
              </span>
            </div>
          </div>
        </div>
      </CardHeader>
      <CardContent className="p-3 space-y-3">
        <BotStatusPanel status={botStatus} isConnected={isConnected} />
        
        {error && (
          <div className="p-2 rounded-md bg-red-500/10 border border-red-500/20">
            <div className="flex items-center gap-1.5">
              <AlertTriangle className="w-3 h-3 text-red-400" />
              <span className="text-[9px] text-red-400">{error}</span>
            </div>
          </div>
        )}

        <div className="space-y-1.5 max-h-[300px] overflow-y-auto">
          {notifications.length === 0 ? (
            <div className="p-4 text-center">
              <Activity className="w-5 h-5 text-zinc-700 mx-auto mb-2" />
              <p className="text-[10px] text-zinc-600">
                {isConnected ? "Waiting for trades..." : "Connect to bot to see executions"}
              </p>
            </div>
          ) : (
            notifications.map((notification, idx) => (
              <NotificationItem key={`${notification.timestamp}-${idx}`} notification={notification} />
            ))
          )}
        </div>
      </CardContent>
    </Card>
  );
}
