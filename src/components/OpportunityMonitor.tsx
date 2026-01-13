"use client";

import { useState, useEffect, useCallback, useRef } from 'react';
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Progress } from "@/components/ui/progress";
import { 
  Search, 
  RefreshCw, 
  TrendingUp, 
  TrendingDown,
  Zap, 
  Shield,
  ShieldCheck,
  ShieldAlert,
  Activity,
  BarChart3,
  Waves,
  Link2,
  Clock,
  AlertTriangle,
  CheckCircle2,
  XCircle,
  Loader2,
  Target,
  Brain,
  Users,
  ChartLine,
  Timer
} from "lucide-react";

type OpportunityType = 
  | 'SINGLE_MARKET_ARB' 
  | 'PROB_BONDS'
  | 'LP_MAKER'
  | 'FAVORITE_LONGSHOT'
  | 'MEAN_REVERSION'
  | 'CONTRARIAN'
  | 'CORRELATED_MISPRICING' 
  | 'LIQUIDITY_IMBALANCE' 
  | 'IRREGULARITY' 
  | 'VOLUME_SPIKE'
  | 'UNDERDOG_VALUE';

interface Opportunity {
  id: string;
  type: OpportunityType;
  market: string;
  marketId: string;
  description: string;
  confidence: number;
  winRate: number;
  actionable: boolean;
  timestamp: string;
  strategy: string;
  riskLevel: 'LOW' | 'MEDIUM' | 'HIGH';
    metrics: {
      priceYes?: number;
      priceNo?: number;
      sum?: number;
      spread?: number;
      volumeUsd?: number;
      liquidity?: number;
      bidDepth?: number;
      askDepth?: number;
      potentialProfitPct: number; // MANDATORY for v3.5.0 Industrial Filter
      expectedValue?: number;
      daysToExpiry?: number;
      annualizedReturn?: number;
      zScore?: number;
    };

}

interface Stats {
  totalMarkets: number;
  binaryMarkets: number;
  scanTimeMs: number;
  opportunities: {
    total: number;
    actionable: number;
    byType: Record<string, number>;
    byRisk: {
      low: number;
      medium: number;
      high: number;
    };
    avgWinRate: string;
  };
}

const TYPE_CONFIG: Record<OpportunityType, { label: string; color: string; icon: React.ReactNode; bgColor: string; winRate: string }> = {
  SINGLE_MARKET_ARB: { 
    label: 'Single-Market Arb', 
    color: 'bg-emerald-600', 
    bgColor: 'bg-emerald-500/10 border-emerald-500/30',
    icon: <Zap className="w-4 h-4" />,
    winRate: '100%'
  },
  PROB_BONDS: { 
    label: 'Prob. Bonds', 
    color: 'bg-indigo-600', 
    bgColor: 'bg-indigo-500/10 border-indigo-500/30',
    icon: <Timer className="w-4 h-4" />,
    winRate: '98%'
  },
  LP_MAKER: { 
    label: 'LP / Maker', 
    color: 'bg-orange-600', 
    bgColor: 'bg-orange-500/10 border-orange-500/30',
    icon: <BarChart3 className="w-4 h-4" />,
    winRate: '85%'
  },
  MEAN_REVERSION: { 
    label: 'Mean Reversion', 
    color: 'bg-violet-600', 
    bgColor: 'bg-violet-500/10 border-violet-500/30',
    icon: <ChartLine className="w-4 h-4" />,
    winRate: '70%'
  },
  CONTRARIAN: { 
    label: 'Contrarian', 
    color: 'bg-rose-600', 
    bgColor: 'bg-rose-500/10 border-rose-500/30',
    icon: <Users className="w-4 h-4" />,
    winRate: '68%'
  },
  FAVORITE_LONGSHOT: { 
    label: 'Fav-Longshot', 
    color: 'bg-amber-600', 
    bgColor: 'bg-amber-500/10 border-amber-500/30',
    icon: <Target className="w-4 h-4" />,
    winRate: '65%'
  },
  IRREGULARITY: { 
    label: 'Irregularity', 
    color: 'bg-yellow-600', 
    bgColor: 'bg-yellow-500/10 border-yellow-500/30',
    icon: <AlertTriangle className="w-4 h-4" />,
    winRate: '60%'
  },
  CORRELATED_MISPRICING: { 
    label: 'Correlated', 
    color: 'bg-pink-600', 
    bgColor: 'bg-pink-500/10 border-pink-500/30',
    icon: <Link2 className="w-4 h-4" />,
    winRate: '58%'
  },
  VOLUME_SPIKE: { 
    label: 'Volume Spike', 
    color: 'bg-cyan-600', 
    bgColor: 'bg-cyan-500/10 border-cyan-500/30',
    icon: <Activity className="w-4 h-4" />,
    winRate: '55%'
  },
  LIQUIDITY_IMBALANCE: { 
    label: 'Liquidity', 
    color: 'bg-teal-600', 
    bgColor: 'bg-teal-500/10 border-teal-500/30',
    icon: <TrendingUp className="w-4 h-4" />,
    winRate: '52%'
  },
  UNDERDOG_VALUE: { 
    label: 'Underdog', 
    color: 'bg-red-600', 
    bgColor: 'bg-red-500/10 border-red-500/30',
    icon: <TrendingDown className="w-4 h-4" />,
    winRate: '52%'
  },
};

const RISK_CONFIG = {
  LOW: { color: 'text-emerald-400', bg: 'bg-emerald-500/20', icon: <ShieldCheck className="w-3 h-3" /> },
  MEDIUM: { color: 'text-yellow-400', bg: 'bg-yellow-500/20', icon: <Shield className="w-3 h-3" /> },
  HIGH: { color: 'text-red-400', bg: 'bg-red-500/20', icon: <ShieldAlert className="w-3 h-3" /> },
};

export function OpportunityMonitor() {
  const [opportunities, setOpportunities] = useState<Opportunity[]>([]);
  const [stats, setStats] = useState<Stats | null>(null);
  const [status, setStatus] = useState<'IDLE' | 'SCANNING' | 'ERROR'>('IDLE');
  const [scanProgress, setScanProgress] = useState(0);
  const [lastScan, setLastScan] = useState<string | null>(null);
  const [activeFilter, setActiveFilter] = useState<OpportunityType | 'ALL'>('ALL');
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [riskFilter, setRiskFilter] = useState<'ALL' | 'LOW' | 'MEDIUM' | 'HIGH'>('ALL');

  const isScanningRef = useRef(false);
  const abortControllerRef = useRef<AbortController | null>(null);

  const startScanning = useCallback(async () => {
    if (isScanningRef.current) return;
    isScanningRef.current = true;
    setStatus('SCANNING');
    setScanProgress(0);
    
    abortControllerRef.current = new AbortController();
    
    try {
      const res = await fetch('/api/markets', { 
        cache: 'no-store',
        signal: abortControllerRef.current.signal
      });
      const data = await res.json();
      
      setScanProgress(100);
      
      if (data.opportunities) {
        setOpportunities(data.opportunities);
        setStats(data.stats);
        setLastScan(new Date().toLocaleTimeString());
      }
      
      setStatus('IDLE');
      setScanProgress(0);
    } catch (error: unknown) {
      if (error instanceof Error && error.name === 'AbortError') {
        // Scan was cancelled, do nothing
      } else {
        console.error("Scan error:", error);
        setStatus('ERROR');
      }
    } finally {
      isScanningRef.current = false;
      abortControllerRef.current = null;
    }
  }, []);

  useEffect(() => {
    let isMounted = true;
    let timeoutId: NodeJS.Timeout;
    
    const scanLoop = async () => {
      if (!isMounted || !autoRefresh) {
        return;
      }
      
      await startScanning();
      
      if (isMounted && autoRefresh) {
        timeoutId = setTimeout(scanLoop, 3000);
      }
    };
    
    if (autoRefresh) {
      scanLoop();
    } else {
      if (abortControllerRef.current) {
        abortControllerRef.current.abort();
      }
      isScanningRef.current = false;
      setStatus('IDLE');
    }
    
    return () => {
      isMounted = false;
      if (abortControllerRef.current) {
        abortControllerRef.current.abort();
      }
      if (timeoutId) clearTimeout(timeoutId);
    };
  }, [autoRefresh, startScanning]);

  const filteredOpportunities = opportunities.filter(o => {
    const typeMatch = activeFilter === 'ALL' || o.type === activeFilter;
    const riskMatch = riskFilter === 'ALL' || o.riskLevel === riskFilter;
    return typeMatch && riskMatch;
  });

  const getWinRateColor = (winRate: number) => {
    if (winRate >= 0.80) return 'text-emerald-400';
    if (winRate >= 0.60) return 'text-yellow-400';
    return 'text-orange-400';
  };

  return (
    <div className="space-y-6">
      <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
        <Card className="bg-zinc-900/80 border-zinc-800 text-white backdrop-blur-sm">
          <CardHeader className="pb-1 pt-3 px-4">
            <CardTitle className="text-[10px] font-medium text-zinc-500 uppercase tracking-wider flex items-center gap-1">
              <Search className="w-3 h-3" /> Status
            </CardTitle>
          </CardHeader>
          <CardContent className="px-4 pb-3">
            <div className="flex items-center justify-between">
              <span className="text-lg font-black tracking-tight">
                {status === 'SCANNING' ? 'ACTIVE' : status === 'ERROR' ? 'ERROR' : 'READY'}
              </span>
              {status === 'SCANNING' && <Loader2 className="w-4 h-4 animate-spin text-emerald-500" />}
              {status === 'IDLE' && <CheckCircle2 className="w-4 h-4 text-emerald-500" />}
              {status === 'ERROR' && <XCircle className="w-4 h-4 text-red-500" />}
            </div>
            {status === 'SCANNING' && (
              <Progress value={scanProgress} className="mt-2 h-1 bg-zinc-800" />
            )}
          </CardContent>
        </Card>

        <Card className="bg-zinc-900/80 border-zinc-800 text-white backdrop-blur-sm">
          <CardHeader className="pb-1 pt-3 px-4">
            <CardTitle className="text-[10px] font-medium text-zinc-500 uppercase tracking-wider flex items-center gap-1">
              <Zap className="w-3 h-3 text-yellow-400" /> Opportunities
            </CardTitle>
          </CardHeader>
          <CardContent className="px-4 pb-3">
            <div className="text-lg font-black tracking-tight">{opportunities.length}</div>
            <p className="text-[9px] text-zinc-600 uppercase tracking-wider">
              {stats?.opportunities?.actionable || 0} actionable
            </p>
          </CardContent>
        </Card>

        <Card className="bg-zinc-900/80 border-zinc-800 text-white backdrop-blur-sm">
          <CardHeader className="pb-1 pt-3 px-4">
            <CardTitle className="text-[10px] font-medium text-zinc-500 uppercase tracking-wider flex items-center gap-1">
              <Brain className="w-3 h-3 text-violet-400" /> Avg Win Rate
            </CardTitle>
          </CardHeader>
          <CardContent className="px-4 pb-3">
            <div className="text-lg font-black tracking-tight text-emerald-400">
              {stats?.opportunities?.avgWinRate || '0'}%
            </div>
            <p className="text-[9px] text-zinc-600 uppercase tracking-wider">
              Backtested strategies
            </p>
          </CardContent>
        </Card>

        <Card className="bg-zinc-900/80 border-zinc-800 text-white backdrop-blur-sm">
          <CardHeader className="pb-1 pt-3 px-4">
            <CardTitle className="text-[10px] font-medium text-zinc-500 uppercase tracking-wider flex items-center gap-1">
              <ShieldCheck className="w-3 h-3 text-emerald-400" /> Low Risk
            </CardTitle>
          </CardHeader>
          <CardContent className="px-4 pb-3">
            <div className="text-lg font-black tracking-tight text-emerald-400">
              {stats?.opportunities?.byRisk?.low || 0}
            </div>
            <p className="text-[9px] text-zinc-600 uppercase tracking-wider">
              Safest trades
            </p>
          </CardContent>
        </Card>

        <Card className="bg-zinc-900/80 border-zinc-800 text-white backdrop-blur-sm">
          <CardHeader className="pb-1 pt-3 px-4">
            <CardTitle className="text-[10px] font-medium text-zinc-500 uppercase tracking-wider flex items-center gap-1">
              <Clock className="w-3 h-3 text-blue-400" /> Scan Time
            </CardTitle>
          </CardHeader>
          <CardContent className="px-4 pb-3">
            <div className="text-lg font-black">{stats?.scanTimeMs || 0}ms</div>
            <p className="text-[9px] text-zinc-600 uppercase tracking-wider">
              {stats?.totalMarkets || 0} markets
            </p>
          </CardContent>
        </Card>
      </div>

      <div className="flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4">
            <div className="flex items-center gap-4 flex-wrap">
              <h3 className="text-base font-black text-white tracking-tight flex items-center gap-2">
                <Activity className="w-4 h-4 text-emerald-500" /> OPPORTUNITY FEED
              </h3>
              
              <div className="flex items-center gap-1.5 px-2 py-1 rounded bg-emerald-500/10 border border-emerald-500/20">
                <ShieldCheck className="w-3 h-3 text-emerald-400" />
                <span className="text-[10px] font-black text-emerald-400 uppercase tracking-widest">0.5% Min Profit Filter Active</span>
              </div>
            
            <div className="flex items-center gap-2">
              <span className="text-[10px] text-zinc-500 uppercase">Risk:</span>
              {(['ALL', 'LOW', 'MEDIUM', 'HIGH'] as const).map((risk) => (
                <button
                  key={risk}
                  onClick={() => setRiskFilter(risk)}
                  className={`text-[10px] px-2 py-1 rounded-md transition-all ${
                    riskFilter === risk 
                      ? 'bg-zinc-700 text-white' 
                      : 'bg-zinc-900 text-zinc-500 hover:bg-zinc-800'
                  }`}
                >
                  {risk}
                </button>
              ))}
            </div>

            <div className="flex items-center gap-2 ml-2">
              <span className="text-[10px] text-zinc-500 uppercase">Auto Scan:</span>
              <button
                onClick={() => setAutoRefresh(!autoRefresh)}
                className={`relative inline-flex h-5 w-10 items-center rounded-full transition-colors focus:outline-none ${
                  autoRefresh ? 'bg-emerald-600' : 'bg-zinc-700'
                }`}
              >
                <span
                  className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform ${
                    autoRefresh ? 'translate-x-5.5' : 'translate-x-1'
                  }`}
                />
              </button>
              <span className={`text-[9px] font-bold ${autoRefresh ? 'text-emerald-400' : 'text-zinc-500'}`}>
                {autoRefresh ? 'ON' : 'OFF'}
              </span>
            </div>
          </div>
        
        <button 
          onClick={startScanning}
          disabled={status === 'SCANNING'}
          className="flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 disabled:cursor-not-allowed text-white px-4 py-2 rounded-lg transition-all font-bold text-xs tracking-wide"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${status === 'SCANNING' ? 'animate-spin' : ''}`} />
          {status === 'SCANNING' ? 'SCANNING...' : 'DEEP SCAN'}
        </button>
      </div>

      <Tabs defaultValue="ALL" className="w-full">
        <TabsList className="bg-zinc-900/50 border border-zinc-800 p-1 flex-wrap h-auto gap-1">
          <TabsTrigger 
            value="ALL" 
            onClick={() => setActiveFilter('ALL')}
            className="data-[state=active]:bg-zinc-700 text-[10px] px-2 py-1"
          >
            All ({opportunities.length})
          </TabsTrigger>
          {Object.entries(TYPE_CONFIG).map(([type, config]) => {
            const count = opportunities.filter(o => o.type === type).length;
            if (count === 0) return null;
            return (
              <TabsTrigger 
                key={type} 
                value={type}
                onClick={() => setActiveFilter(type as OpportunityType)}
                className="data-[state=active]:bg-zinc-700 text-[10px] flex items-center gap-1 px-2 py-1"
              >
                {config.icon}
                <span className="hidden sm:inline">{config.label}</span>
                <span className="text-zinc-500">({count})</span>
              </TabsTrigger>
            );
          })}
        </TabsList>

        <TabsContent value={activeFilter} className="mt-4">
          <ScrollArea className="h-[480px] rounded-xl border border-zinc-800 bg-zinc-950/80 p-3">
            <div className="space-y-2">
              {filteredOpportunities.length === 0 && status !== 'SCANNING' && (
                <div className="flex flex-col items-center justify-center h-full py-20 text-zinc-600">
                  <Search className="w-10 h-10 mb-4 opacity-20" />
                  <p className="text-xs">No opportunities found. Run a deep scan.</p>
                </div>
              )}
              
              {filteredOpportunities.map((op, index) => {
                const config = TYPE_CONFIG[op.type];
                const riskConfig = RISK_CONFIG[op.riskLevel];
                return (
                  <div 
                    key={op.id} 
                    className={`p-3 rounded-lg border ${config.bgColor} backdrop-blur-sm transition-all hover:scale-[1.005] animate-in fade-in slide-in-from-bottom-1`}
                    style={{ animationDelay: `${index * 20}ms` }}
                  >
                    <div className="flex flex-col lg:flex-row lg:items-start justify-between gap-3">
                      <div className="space-y-1.5 flex-1 min-w-0">
                          <div className="flex items-center gap-1.5 flex-wrap">
                            <Badge className={`${config.color} text-white text-[9px] font-bold tracking-wider px-1.5 py-0.5`}>
                              {config.icon}
                              <span className="ml-1">{config.label.toUpperCase()}</span>
                            </Badge>
                            <Badge variant="outline" className={`${riskConfig.bg} ${riskConfig.color} text-[9px] border-0 px-1.5 py-0.5 flex items-center gap-1`}>
                              {riskConfig.icon}
                              {op.riskLevel}
                            </Badge>
                            {op.actionable && (
                              <Badge variant="outline" className="border-emerald-500/50 text-emerald-400 text-[9px] px-1.5 py-0.5 flex items-center gap-1">
                                <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 animate-pulse" />
                                LIVE ACTIONABLE
                              </Badge>
                            )}
                          </div>

                        
                        <h4 className="font-bold text-zinc-100 text-xs leading-tight truncate">{op.market}</h4>
                        <p className="text-[11px] text-zinc-400 leading-snug">{op.description}</p>
                        
                        <div className="flex gap-2 flex-wrap text-[9px] text-zinc-500 font-mono">
                          {op.metrics.priceYes !== undefined && (
                            <span>YES: <span className="text-zinc-300">${op.metrics.priceYes.toFixed(3)}</span></span>
                          )}
                          {op.metrics.priceNo !== undefined && (
                            <span>NO: <span className="text-zinc-300">${op.metrics.priceNo.toFixed(3)}</span></span>
                          )}
                          {op.metrics.sum !== undefined && (
                            <span>SUM: <span className={op.metrics.sum < 0.98 ? 'text-emerald-400' : 'text-zinc-300'}>
                              ${op.metrics.sum.toFixed(3)}
                            </span></span>
                          )}
                          {op.metrics.zScore !== undefined && (
                            <span>Z: <span className="text-violet-400">{op.metrics.zScore.toFixed(2)}</span></span>
                          )}
                          {op.metrics.daysToExpiry !== undefined && (
                            <span>EXP: <span className="text-indigo-400">{op.metrics.daysToExpiry.toFixed(0)}d</span></span>
                          )}
                          {op.metrics.annualizedReturn !== undefined && (
                            <span>APR: <span className="text-emerald-400">{op.metrics.annualizedReturn.toFixed(0)}%</span></span>
                          )}
                          {op.metrics.liquidity !== undefined && op.metrics.liquidity > 0 && (
                            <span>LIQ: <span className="text-blue-400">${(op.metrics.liquidity / 1000).toFixed(0)}K</span></span>
                          )}
                        </div>
                        
                        <div className="text-[9px] text-zinc-600 italic">{op.strategy}</div>
                      </div>
                      
                      <div className="flex lg:flex-col items-center lg:items-end gap-3 lg:gap-1 min-w-[90px]">
                        <div className="text-center lg:text-right">
                          <div className="text-[9px] text-zinc-600 uppercase tracking-wider">Win Rate</div>
                          <div className={`text-xl font-black tracking-tight ${getWinRateColor(op.winRate)}`}>
                            {(op.winRate * 100).toFixed(0)}%
                          </div>
                        </div>
                        {op.metrics.potentialProfitPct !== undefined && (
                          <div className="text-center lg:text-right">
                            <div className="text-[9px] text-zinc-600 uppercase">Profit</div>
                            <div className="text-sm font-bold text-emerald-400">
                              +{op.metrics.potentialProfitPct.toFixed(1)}%
                            </div>
                          </div>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </ScrollArea>
        </TabsContent>
      </Tabs>
    </div>
  );
}
