import { NextResponse } from 'next/server';

export const dynamic = 'force-dynamic';

const SECURITY_HEADERS = {
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'DENY',
  'Cache-Control': 'no-store, no-cache, must-revalidate',
  'Pragma': 'no-cache',
};

interface OrderBookLevel {
  price: string;
  size: string;
}

interface RawOrderBook {
  market: string;
  asset_id: string;
  bids: OrderBookLevel[];
  asks: OrderBookLevel[];
  hash: string;
  timestamp: string;
}

interface AnalyzedOrderBook {
  tokenId: string;
  timestamp: string;
  analysis: {
    bestBid: number;
    bestAsk: number;
    spread: number;
    spreadPct: number;
    midPrice: number;
    totalBidDepth: number;
    totalAskDepth: number;
    bidDepthAt1Pct: number;
    askDepthAt1Pct: number;
    bidDepthAt5Pct: number;
    askDepthAt5Pct: number;
    imbalance: number;
    imbalanceDirection: 'BUY_PRESSURE' | 'SELL_PRESSURE' | 'BALANCED';
    liquidityScore: number;
    bidLevels: number;
    askLevels: number;
    vwapBid: number;
    vwapAsk: number;
  };
  opportunities: {
    wideSpread: boolean;
    liquidityImbalance: boolean;
    thinBook: boolean;
    marketMakingViable: boolean;
  };
  rawBids: { price: number; size: number; cumulative: number }[];
  rawAsks: { price: number; size: number; cumulative: number }[];
}

async function fetchOrderBook(tokenId: string): Promise<RawOrderBook | null> {
  try {
    const response = await fetch(`https://clob.polymarket.com/book?token_id=${tokenId}`, {
      headers: {
        'Accept': 'application/json',
      },
    });
    
    if (!response.ok) return null;
    return response.json();
  } catch {
    return null;
  }
}

function analyzeOrderBook(tokenId: string, raw: RawOrderBook): AnalyzedOrderBook {
  const bids = raw.bids.map(b => ({
    price: parseFloat(b.price),
    size: parseFloat(b.size),
    cumulative: 0
  })).sort((a, b) => b.price - a.price);
  
  const asks = raw.asks.map(a => ({
    price: parseFloat(a.price),
    size: parseFloat(a.size),
    cumulative: 0
  })).sort((a, b) => a.price - b.price);

  let cumBid = 0;
  for (const bid of bids) {
    cumBid += bid.size;
    bid.cumulative = cumBid;
  }

  let cumAsk = 0;
  for (const ask of asks) {
    cumAsk += ask.size;
    ask.cumulative = cumAsk;
  }

  const bestBid = bids[0]?.price || 0;
  const bestAsk = asks[0]?.price || 1;
  const spread = bestAsk - bestBid;
  const midPrice = (bestBid + bestAsk) / 2;
  const spreadPct = midPrice > 0 ? (spread / midPrice) * 100 : 0;

  const totalBidDepth = bids.reduce((sum, b) => sum + b.size, 0);
  const totalAskDepth = asks.reduce((sum, a) => sum + a.size, 0);

  const bidDepthAt1Pct = bids
    .filter(b => b.price >= midPrice * 0.99)
    .reduce((sum, b) => sum + b.size, 0);
  const askDepthAt1Pct = asks
    .filter(a => a.price <= midPrice * 1.01)
    .reduce((sum, a) => sum + a.size, 0);

  const bidDepthAt5Pct = bids
    .filter(b => b.price >= midPrice * 0.95)
    .reduce((sum, b) => sum + b.size, 0);
  const askDepthAt5Pct = asks
    .filter(a => a.price <= midPrice * 1.05)
    .reduce((sum, a) => sum + a.size, 0);

  const totalDepth = totalBidDepth + totalAskDepth;
  const imbalance = totalDepth > 0 ? (totalBidDepth - totalAskDepth) / totalDepth : 0;
  
  let imbalanceDirection: 'BUY_PRESSURE' | 'SELL_PRESSURE' | 'BALANCED' = 'BALANCED';
  if (imbalance > 0.3) imbalanceDirection = 'BUY_PRESSURE';
  else if (imbalance < -0.3) imbalanceDirection = 'SELL_PRESSURE';

  let vwapBidNum = 0, vwapBidDen = 0;
  for (const bid of bids.slice(0, 10)) {
    vwapBidNum += bid.price * bid.size;
    vwapBidDen += bid.size;
  }
  const vwapBid = vwapBidDen > 0 ? vwapBidNum / vwapBidDen : 0;

  let vwapAskNum = 0, vwapAskDen = 0;
  for (const ask of asks.slice(0, 10)) {
    vwapAskNum += ask.price * ask.size;
    vwapAskDen += ask.size;
  }
  const vwapAsk = vwapAskDen > 0 ? vwapAskNum / vwapAskDen : 0;

  const liquidityScore = Math.min(100, Math.log10(totalDepth + 1) * 20);

  const wideSpread = spreadPct > 3;
  const liquidityImbalance = Math.abs(imbalance) > 0.4;
  const thinBook = totalDepth < 100;
  const marketMakingViable = spreadPct > 1 && spreadPct < 10 && totalDepth > 500;

  return {
    tokenId,
    timestamp: raw.timestamp || new Date().toISOString(),
    analysis: {
      bestBid,
      bestAsk,
      spread,
      spreadPct,
      midPrice,
      totalBidDepth,
      totalAskDepth,
      bidDepthAt1Pct,
      askDepthAt1Pct,
      bidDepthAt5Pct,
      askDepthAt5Pct,
      imbalance,
      imbalanceDirection,
      liquidityScore,
      bidLevels: bids.length,
      askLevels: asks.length,
      vwapBid,
      vwapAsk,
    },
    opportunities: {
      wideSpread,
      liquidityImbalance,
      thinBook,
      marketMakingViable,
    },
    rawBids: bids.slice(0, 20),
    rawAsks: asks.slice(0, 20),
  };
}

export async function GET(request: Request) {
  const { searchParams } = new URL(request.url);
  const tokenId = searchParams.get('token_id');

  if (!tokenId) {
    return new NextResponse(JSON.stringify({ error: 'token_id is required' }), { 
      status: 400,
      headers: { ...SECURITY_HEADERS, 'Content-Type': 'application/json' }
    });
  }

  try {
    const raw = await fetchOrderBook(tokenId);
    
    if (!raw) {
      return new NextResponse(JSON.stringify({ error: 'Order book not found' }), { 
        status: 404,
        headers: { ...SECURITY_HEADERS, 'Content-Type': 'application/json' }
      });
    }

    const analysis = analyzeOrderBook(tokenId, raw);

    return new NextResponse(JSON.stringify(analysis), {
      status: 200,
      headers: { ...SECURITY_HEADERS, 'Content-Type': 'application/json' }
    });
  } catch (error: any) {
    console.error(`[ORDERBOOK_API_ERROR] ${new Date().toISOString()}:`, error);
    return new NextResponse(JSON.stringify({ 
      error: 'Internal Server Error',
      message: process.env.NODE_ENV === 'development' ? error.message : undefined,
    }), { 
      status: 500,
      headers: { ...SECURITY_HEADERS, 'Content-Type': 'application/json' }
    });
  }
}
