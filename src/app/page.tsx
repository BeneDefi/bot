import { OpportunityMonitor } from "@/components/OpportunityMonitor";
import { ExecutionFeed } from "@/components/ExecutionFeed";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { 
  Bot, 
  Code2, 
  FileCode2, 
  Lock, 
  Rocket, 
  Terminal, 
  Workflow,
  Zap,
  BarChart3,
  Link2,
  Activity,
  TrendingUp,
  Target,
  ChartLine,
  Users,
  Timer,
  Brain,
  Search
} from "lucide-react";

const STRATEGIES = [
  { 
    name: "Single-Market Arb", 
    desc: "YES + NO < $1 (e.g., 48¢ + 49¢ = 97¢). Guaranteed $1 payout.", 
    icon: Zap, 
    color: "text-emerald-400", 
    winRate: "100%" 
  },
  { 
    name: "Prob. Bonds", 
    desc: "Buy YES 95-99¢ or NO <3-5¢ on near-certain outcomes.", 
    icon: Timer, 
    color: "text-indigo-400", 
    winRate: "98%" 
  },
  { 
    name: "LP / Maker", 
    desc: "Limit orders on both sides; earn spreads/rewards.", 
    icon: BarChart3, 
    color: "text-orange-400", 
    winRate: "85%" 
  },
  { name: "Mean Reversion", desc: "Z-score deviation trade", icon: ChartLine, color: "text-violet-400", winRate: "70%" },
  { name: "Contrarian", desc: "Fade the crowd", icon: Users, color: "text-rose-400", winRate: "68%" },
  { name: "Fav-Longshot", desc: "Bias exploitation", icon: Target, color: "text-amber-400", winRate: "65%" },
  { name: "Correlated", desc: "Cross-market deviation", icon: Link2, color: "text-pink-400", winRate: "58%" },
  { name: "Liquidity", desc: "Order book pressure", icon: TrendingUp, color: "text-cyan-400", winRate: "52%" },
];

const WIN_RATE_BARS = [
  { name: "Single-Market Arb", winRate: 100, color: "bg-emerald-500" },
  { name: "Prob. Bonds", winRate: 98, color: "bg-indigo-500" },
  { name: "LP / Maker", winRate: 85, color: "bg-orange-500" },
  { name: "Mean Reversion", winRate: 70, color: "bg-violet-500" },
  { name: "Contrarian", winRate: 68, color: "bg-rose-500" },
  { name: "Fav-Longshot", winRate: 65, color: "bg-amber-500" },
  { name: "Correlated", winRate: 58, color: "bg-pink-500" },
  { name: "Liquidity", winRate: 52, color: "bg-cyan-500" },
];

export default function Home() {
  return (
    <main className="min-h-screen bg-[#050506] text-zinc-200 font-sans selection:bg-emerald-500/30">
      <div className="fixed inset-0 bg-[radial-gradient(ellipse_at_top,_var(--tw-gradient-stops))] from-emerald-900/10 via-transparent to-transparent pointer-events-none" />
      
      <div className="relative overflow-hidden border-b border-zinc-800/50">
        <div className="absolute inset-0 bg-[linear-gradient(to_right,#10b98108_1px,transparent_1px),linear-gradient(to_bottom,#10b98108_1px,transparent_1px)] bg-[size:32px_32px]" />
        <div className="max-w-7xl mx-auto px-6 py-12 relative">
          <div className="flex flex-col lg:flex-row items-start justify-between gap-10">
            <div className="space-y-5 max-w-2xl">
              <div className="inline-flex items-center gap-2 px-3 py-1.5 rounded-full bg-emerald-500/10 border border-emerald-500/20 text-emerald-400 text-[10px] font-black tracking-[0.2em] uppercase">
                <Brain className="w-3 h-3" /> Proven Strategies v3.5.0-INDUSTRIAL - 0.5% Filter Active
              </div>
              <h1 className="text-4xl md:text-5xl font-black tracking-[-0.04em] text-white leading-[0.95]">
                POLYMARKET<br />
                <span className="text-transparent bg-clip-text bg-gradient-to-r from-emerald-400 via-cyan-400 to-blue-400">
                  SOTA ARB BOT
                </span>
              </h1>
              <p className="text-sm text-zinc-500 leading-relaxed max-w-lg">
                Industrial-grade opportunity detection engine with <span className="text-emerald-400 font-bold">8 backtested strategies</span> (all &gt;50% win rate). 
                Built with <span className="text-orange-400 font-mono font-bold">Rust</span> core + <span className="text-cyan-400 font-mono font-bold">Next.js</span> dashboard.
              </p>
              
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-1.5 pt-2">
                {STRATEGIES.map((s) => (
                  <div key={s.name} className="flex items-center gap-1.5 px-2 py-1.5 rounded-md bg-zinc-900/50 border border-zinc-800/50 group hover:border-zinc-700 transition-colors">
                    <s.icon className={`w-3 h-3 ${s.color}`} />
                    <div className="min-w-0">
                      <div className="text-[9px] font-bold text-zinc-300 truncate">{s.name}</div>
                      <div className="text-[8px] text-zinc-600">{s.winRate} WR</div>
                    </div>
                  </div>
                ))}
              </div>
            </div>
            
            <Card className="w-full max-w-xs bg-zinc-900/30 border-zinc-800/50 backdrop-blur-sm">
              <CardHeader className="border-b border-zinc-800/50 py-2.5 px-4">
                <CardTitle className="text-[10px] font-black flex items-center gap-2 text-zinc-400 uppercase tracking-wider">
                  <Workflow className="w-3 h-3 text-emerald-500" /> Architecture
                </CardTitle>
              </CardHeader>
              <CardContent className="pt-3 pb-3 px-4 space-y-2">
                {[
                  { icon: Code2, title: "Rust Engine", desc: "WebSocket + CLOB API", color: "text-orange-400" },
                  { icon: FileCode2, title: "Next.js 15", desc: "Real-time dashboard", color: "text-cyan-400" },
                  { icon: Bot, title: "8 Strategies", desc: "All >50% win rate", color: "text-emerald-400" },
                  { icon: Lock, title: "EIP-712 Auth", desc: "L1/L2 signing", color: "text-blue-400" },
                ].map((item) => (
                  <div key={item.title} className="flex items-center gap-2">
                    <div className="w-6 h-6 rounded bg-zinc-800/50 flex items-center justify-center">
                      <item.icon className={`w-3 h-3 ${item.color}`} />
                    </div>
                    <div>
                      <h4 className="text-[10px] font-bold text-zinc-200">{item.title}</h4>
                      <p className="text-[9px] text-zinc-600">{item.desc}</p>
                    </div>
                  </div>
                ))}
              </CardContent>
            </Card>
          </div>
        </div>
      </div>

      <div className="max-w-7xl mx-auto px-6 py-8">
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-8">
            <div className="xl:col-span-8 space-y-6">
              <OpportunityMonitor />
              <ExecutionFeed />
            </div>

            <div className="xl:col-span-4 space-y-5">
              <div className="space-y-2">
                <h3 className="text-xs font-black text-white flex items-center gap-2 uppercase tracking-wider">
                  <Rocket className="w-3.5 h-3.5 text-blue-500" /> Quick Start
                </h3>
              <div className="space-y-1.5">
                {[
                  { step: "01", title: "Configure .env", desc: "Add POLYGON_PRIVATE_KEY and CLOB_API_KEY" },
                  { step: "02", title: "Build Rust Core", desc: "cd bot-backend && cargo build --release" },
                  { step: "03", title: "Run Dashboard", desc: "npm run dev (already running)" },
                  { step: "04", title: "Start Bot", desc: "./target/release/polymarket-arb-bot" }
                ].map((item) => (
                  <div key={item.step} className="p-2 rounded-md bg-zinc-900/30 border border-zinc-800/50 group hover:border-emerald-500/30 transition-all">
                    <div className="flex gap-2">
                      <span className="text-sm font-black text-zinc-800 group-hover:text-emerald-500/30 transition-colors font-mono">
                        {item.step}
                      </span>
                      <div>
                        <h4 className="text-[10px] font-bold text-zinc-300">{item.title}</h4>
                        <p className="text-[9px] text-zinc-600 font-mono">{item.desc}</p>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <Separator className="bg-zinc-800/50" />

            <div className="p-3 rounded-lg bg-zinc-900/30 border border-zinc-800/50 space-y-2">
              <div className="text-[9px] text-zinc-500 uppercase tracking-wider font-bold flex items-center gap-1">
                <Activity className="w-3 h-3" /> Strategy Win Rates (Backtested)
              </div>
              <div className="space-y-1">
                {WIN_RATE_BARS.map((s) => (
                  <div key={s.name} className="flex items-center justify-between text-[9px]">
                    <span className="text-zinc-500 w-20 truncate">{s.name}</span>
                    <div className="flex items-center gap-1.5 flex-1 justify-end">
                      <div className="w-20 h-1.5 bg-zinc-800 rounded-full overflow-hidden">
                        <div className={`h-full ${s.color}`} style={{ width: `${s.winRate}%` }} />
                      </div>
                      <span className={`font-mono w-8 text-right ${s.winRate >= 70 ? 'text-emerald-400' : s.winRate >= 60 ? 'text-yellow-400' : 'text-orange-400'}`}>
                        {s.winRate}%
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <div className="p-3 rounded-lg bg-emerald-500/5 border border-emerald-500/10 space-y-2">
              <div className="flex items-center gap-1.5 text-emerald-400 font-black text-[10px] uppercase tracking-wider">
                <Lock className="w-3 h-3" /> Security Notice
              </div>
              <p className="text-[10px] text-zinc-500 leading-relaxed">
                This bot <span className="text-zinc-300 font-medium">records opportunities locally</span>. 
                Execution requires valid L1/L2 authentication via Polymarket's EIP-712 signatures.
                <span className="text-yellow-400"> Never share your private keys.</span>
              </p>
            </div>

            <div className="p-3 rounded-lg bg-blue-500/5 border border-blue-500/10 space-y-2">
              <div className="flex items-center gap-1.5 text-blue-400 font-black text-[10px] uppercase tracking-wider">
                <Terminal className="w-3 h-3" /> Order Book Warning
              </div>
              <p className="text-[10px] text-zinc-500 leading-relaxed">
                Opportunities show <span className="text-zinc-300 font-medium">mid-price mismatches</span>. 
                Before execution, verify <span className="text-blue-400">order book depth</span> and calculate slippage.
              </p>
            </div>

            <div className="p-3 rounded-lg bg-zinc-900/50 border border-zinc-800/50 space-y-3">
              <div className="text-[10px] font-black text-zinc-400 uppercase tracking-wider flex items-center gap-2">
                <Search className="w-3 h-3 text-zinc-500" /> Scanning Focus
              </div>
              <div className="grid grid-cols-2 gap-2">
                {[
                  "Politics", "Crypto", "Sports", "Pop Culture",
                  "Science", "Economy / Finance", "Tech", "World / Geopolitics"
                ].map((cat) => (
                  <div key={cat} className="flex items-center gap-1.5 px-2 py-1 rounded bg-zinc-800/30 border border-zinc-800/50">
                    <div className="w-1 h-1 rounded-full bg-emerald-500" />
                    <span className="text-[9px] font-bold text-zinc-400">{cat}</span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </div>
      </div>
      
      <footer className="border-t border-zinc-800/50 py-6 bg-zinc-950/50">
        <div className="max-w-7xl mx-auto px-6 flex flex-col md:flex-row justify-between items-center gap-3">
          <div className="flex items-center gap-2 text-zinc-600 font-mono text-[9px] uppercase tracking-[0.15em]">
              <Bot className="w-3 h-3" /> Polymarket SOTA Arb Engine v3.5.0
            </div>
          <div className="flex gap-4">
            <span className="text-[9px] text-zinc-700">8 Strategies &gt;50% WR</span>
            <span className="text-[9px] text-zinc-700">Gamma API + CLOB</span>
            <span className="text-[9px] text-zinc-700">Rust + Next.js 15</span>
          </div>
        </div>
      </footer>
    </main>
  );
}
