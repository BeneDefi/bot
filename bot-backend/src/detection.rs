use crate::config::Config;
use crate::types::{
    Market, Opportunity, OpportunityMetadata, OrderBook, Side, StrategyType,
};
use chrono::{Duration as ChronoDuration, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use rust_decimal_macros::dec;
use std::collections::HashMap;
use tracing::{debug, info, instrument};
use uuid::Uuid;

pub struct DetectionEngine {
    config: Config,
    markets: Vec<Market>,
    order_books: HashMap<String, OrderBook>,
    price_history: HashMap<String, Vec<(Decimal, i64)>>,
    crowd_sentiment: HashMap<String, Decimal>,
    detected_ids: HashMap<String, i64>,
}

impl DetectionEngine {
    pub fn new(markets: Vec<Market>, config: Config) -> Self {
        Self {
            config,
            markets,
            order_books: HashMap::new(),
            price_history: HashMap::new(),
            crowd_sentiment: HashMap::new(),
            detected_ids: HashMap::new(),
        }
    }

    pub fn update_markets(&mut self, markets: Vec<Market>) {
        self.markets = markets;
    }

    pub fn get_markets(&self) -> &[Market] {
        &self.markets
    }

    pub fn update_price(&mut self, token_id: &str, price: Decimal) {
        let now = Utc::now().timestamp();
        if let Some(history) = self.price_history.get_mut(token_id) {
            history.push((price, now));
            if history.len() > 200 {
                history.remove(0);
            }
        } else {
            self.price_history
                .insert(token_id.to_string(), vec![(price, now)]);
        }
    }

    pub fn update_order_book(&mut self, order_book: OrderBook) {
        self.order_books
            .insert(order_book.token_id.clone(), order_book);
    }

    pub fn update_sentiment(&mut self, market_id: &str, sentiment: Decimal) {
        self.crowd_sentiment.insert(market_id.to_string(), sentiment);
    }

    fn is_recently_detected(&mut self, opportunity_key: &str) -> bool {
        let now = Utc::now().timestamp();
        if let Some(detected_at) = self.detected_ids.get(opportunity_key) {
            if now - detected_at < 60 {
                return true;
            }
        }
        self.detected_ids.insert(opportunity_key.to_string(), now);
        false
    }

    fn cleanup_old_detections(&mut self) {
        let now = Utc::now().timestamp();
        self.detected_ids.retain(|_, ts| now - *ts < 300);
    }

    #[instrument(skip(self))]
    pub fn detect_all_opportunities(&mut self) -> Vec<Opportunity> {
        self.cleanup_old_detections();
        let mut opportunities = Vec::new();

        for market in &self.markets.clone() {
            if market.liquidity < self.config.min_liquidity
                || market.volume < self.config.min_volume
            {
                continue;
            }

            if let Some(opp) = self.detect_single_market_arb(market) {
                let key = format!("arb-{}", market.condition_id);
                if !self.is_recently_detected(&key) {
                    opportunities.push(opp);
                }
            }

            if let Some(opp) = self.detect_probability_bonds(market) {
                let key = format!("bond-{}", market.condition_id);
                if !self.is_recently_detected(&key) {
                    opportunities.push(opp);
                }
            }

            if let Some(opp) = self.detect_liquidity_provider(market) {
                let key = format!("lp-{}", market.condition_id);
                if !self.is_recently_detected(&key) {
                    opportunities.push(opp);
                }
            }

            if let Some(opp) = self.detect_mean_reversion(market) {
                let key = format!("mean-{}", market.condition_id);
                if !self.is_recently_detected(&key) {
                    opportunities.push(opp);
                }
            }

            if let Some(opp) = self.detect_contrarian(market) {
                let key = format!("cont-{}", market.condition_id);
                if !self.is_recently_detected(&key) {
                    opportunities.push(opp);
                }
            }

            if let Some(opp) = self.detect_fav_longshot(market) {
                let key = format!("fav-{}", market.condition_id);
                if !self.is_recently_detected(&key) {
                    opportunities.push(opp);
                }
            }

            if let Some(opp) = self.detect_liquidity_imbalance(market) {
                let key = format!("liq-{}", market.condition_id);
                if !self.is_recently_detected(&key) {
                    opportunities.push(opp);
                }
            }
        }

        let markets_clone = self.markets.clone();
        let top_markets = &markets_clone[..markets_clone.len().min(50)];
        for i in 0..top_markets.len() {
            for j in (i + 1)..top_markets.len() {
                if let Some(opp) = self.detect_correlated(&top_markets[i], &top_markets[j]) {
                    let key = format!(
                        "corr-{}-{}",
                        top_markets[i].condition_id, top_markets[j].condition_id
                    );
                    if !self.is_recently_detected(&key) {
                        opportunities.push(opp);
                    }
                }
            }
        }

        opportunities.retain(|o| o.profit_potential >= self.config.min_profit_threshold);
        opportunities.sort_by(|a, b| {
            let score_a = a.profit_potential * a.confidence;
            let score_b = b.profit_potential * b.confidence;
            score_b.cmp(&score_a)
        });

        if !opportunities.is_empty() {
            info!(count = opportunities.len(), "Detected opportunities");
        }

        opportunities
    }

    fn detect_single_market_arb(&self, market: &Market) -> Option<Opportunity> {
        if market.tokens.len() != 2 {
            return None;
        }

        let yes_token = market
            .tokens
            .iter()
            .find(|t| t.outcome.to_lowercase() == "yes")?;
        let no_token = market
            .tokens
            .iter()
            .find(|t| t.outcome.to_lowercase() == "no")?;

        let total_cost = yes_token.price + no_token.price;
        let profit = Decimal::ONE - total_cost;

        if profit < self.config.min_profit_threshold {
            return None;
        }

        let (target_token, entry_price, side) = if yes_token.price < no_token.price {
            (yes_token, yes_token.price, Side::Buy)
        } else {
            (no_token, no_token.price, Side::Buy)
        };

        let recommended_size = (self.config.usdc_size_per_trade / entry_price)
            .min(market.liquidity / dec!(10));

        Some(Opportunity {
            id: Uuid::new_v4().to_string(),
            market_id: market.condition_id.clone(),
            market_question: market.question.clone(),
            strategy: StrategyType::SingleMarketArb,
            side,
            token_id: target_token.token_id.clone(),
            outcome: target_token.outcome.clone(),
            entry_price,
            expected_value: Decimal::ONE,
            profit_potential: profit,
            confidence: dec!(0.99),
            recommended_size,
            max_slippage_bps: 10,
            detected_at: Utc::now(),
            expires_at: Some(Utc::now() + ChronoDuration::minutes(5)),
            metadata: OpportunityMetadata {
                yes_price: yes_token.price,
                no_price: no_token.price,
                market_liquidity: market.liquidity,
                market_volume: market.volume,
                book_depth: Decimal::ZERO,
                z_score: None,
                crowd_sentiment: None,
                spread_bps: None,
                imbalance: None,
            },
        })
    }

    fn detect_probability_bonds(&self, market: &Market) -> Option<Opportunity> {
        for token in &market.tokens {
            let price = token.price;
            let is_high_prob_yes =
                token.outcome.to_lowercase() == "yes" && price >= dec!(0.95) && price <= dec!(0.99);
            let is_low_prob_no =
                token.outcome.to_lowercase() == "no" && price >= dec!(0.01) && price <= dec!(0.05);

            if is_high_prob_yes || is_low_prob_no {
                let entry_price = price;
                let profit = if is_high_prob_yes {
                    Decimal::ONE - price
                } else {
                    price
                };

                if profit < self.config.min_profit_threshold {
                    continue;
                }

                let recommended_size = (self.config.usdc_size_per_trade / entry_price)
                    .min(market.liquidity / dec!(10));

                return Some(Opportunity {
                    id: Uuid::new_v4().to_string(),
                    market_id: market.condition_id.clone(),
                    market_question: market.question.clone(),
                    strategy: StrategyType::ProbabilityBonds,
                    side: Side::Buy,
                    token_id: token.token_id.clone(),
                    outcome: token.outcome.clone(),
                    entry_price,
                    expected_value: Decimal::ONE,
                    profit_potential: profit,
                    confidence: dec!(0.95),
                    recommended_size,
                    max_slippage_bps: 20,
                    detected_at: Utc::now(),
                    expires_at: Some(Utc::now() + ChronoDuration::hours(1)),
                    metadata: OpportunityMetadata {
                        yes_price: token.price,
                        no_price: Decimal::ZERO,
                        market_liquidity: market.liquidity,
                        market_volume: market.volume,
                        book_depth: Decimal::ZERO,
                        z_score: None,
                        crowd_sentiment: None,
                        spread_bps: None,
                        imbalance: None,
                    },
                });
            }
        }
        None
    }

    fn detect_liquidity_provider(&self, market: &Market) -> Option<Opportunity> {
        if market.tokens.is_empty() {
            return None;
        }

        let token = &market.tokens[0];
        let order_book = self.order_books.get(&token.token_id)?;

        let spread_bps = order_book.spread_bps()?;
        if spread_bps < 30 || spread_bps > 500 {
            return None;
        }

        let total_depth = order_book.total_bid_depth() + order_book.total_ask_depth();
        if total_depth < dec!(500) {
            return None;
        }

        let spread = order_book.spread()?;
        let mid_price = order_book.mid_price()?;
        let profit = spread * dec!(0.4);

        if profit < self.config.min_profit_threshold {
            return None;
        }

        let recommended_size = (self.config.usdc_size_per_trade / mid_price)
            .min(total_depth / dec!(4));

        Some(Opportunity {
            id: Uuid::new_v4().to_string(),
            market_id: market.condition_id.clone(),
            market_question: market.question.clone(),
            strategy: StrategyType::LiquidityProvider,
            side: Side::Buy,
            token_id: token.token_id.clone(),
            outcome: token.outcome.clone(),
            entry_price: mid_price,
            expected_value: mid_price + profit,
            profit_potential: profit,
            confidence: dec!(0.85),
            recommended_size,
            max_slippage_bps: 5,
            detected_at: Utc::now(),
            expires_at: Some(Utc::now() + ChronoDuration::hours(2)),
            metadata: OpportunityMetadata {
                yes_price: token.price,
                no_price: Decimal::ZERO,
                market_liquidity: market.liquidity,
                market_volume: market.volume,
                book_depth: total_depth,
                z_score: None,
                crowd_sentiment: None,
                spread_bps: Some(spread_bps),
                imbalance: Some(order_book.imbalance()),
            },
        })
    }

    fn detect_mean_reversion(&self, market: &Market) -> Option<Opportunity> {
        for token in &market.tokens {
            let history = self.price_history.get(&token.token_id)?;
            if history.len() < 20 {
                continue;
            }

            let prices: Vec<Decimal> = history.iter().map(|(p, _)| *p).collect();
            let mean: Decimal = prices.iter().sum::<Decimal>() / Decimal::from(prices.len());

            let variance: Decimal = prices
                .iter()
                .map(|p| (*p - mean) * (*p - mean))
                .sum::<Decimal>()
                / Decimal::from(prices.len());

            let std_dev = variance.sqrt().unwrap_or(dec!(0.01));
            if std_dev < dec!(0.005) {
                continue;
            }

            let z_score = (token.price - mean) / std_dev;

            if z_score.abs() >= dec!(2.0) {
                let side = if z_score < Decimal::ZERO {
                    Side::Buy
                } else {
                    Side::Sell
                };
                let profit = (mean - token.price).abs() * dec!(0.7);

                if profit < self.config.min_profit_threshold {
                    continue;
                }

                let recommended_size = (self.config.usdc_size_per_trade / token.price)
                    .min(market.liquidity / dec!(10));

                return Some(Opportunity {
                    id: Uuid::new_v4().to_string(),
                    market_id: market.condition_id.clone(),
                    market_question: market.question.clone(),
                    strategy: StrategyType::MeanReversion,
                    side,
                    token_id: token.token_id.clone(),
                    outcome: token.outcome.clone(),
                    entry_price: token.price,
                    expected_value: mean,
                    profit_potential: profit,
                    confidence: dec!(0.70),
                    recommended_size,
                    max_slippage_bps: 30,
                    detected_at: Utc::now(),
                    expires_at: Some(Utc::now() + ChronoDuration::hours(4)),
                    metadata: OpportunityMetadata {
                        yes_price: token.price,
                        no_price: Decimal::ZERO,
                        market_liquidity: market.liquidity,
                        market_volume: market.volume,
                        book_depth: Decimal::ZERO,
                        z_score: Some(z_score),
                        crowd_sentiment: None,
                        spread_bps: None,
                        imbalance: None,
                    },
                });
            }
        }
        None
    }

    fn detect_contrarian(&self, market: &Market) -> Option<Opportunity> {
        let sentiment = self.crowd_sentiment.get(&market.condition_id)?;
        if sentiment.abs() < dec!(0.75) {
            return None;
        }

        let target_token = if *sentiment > dec!(0.75) {
            market
                .tokens
                .iter()
                .find(|t| t.outcome.to_lowercase() == "no")?
        } else {
            market
                .tokens
                .iter()
                .find(|t| t.outcome.to_lowercase() == "yes")?
        };

        let profit = (sentiment.abs() - dec!(0.5)) * dec!(0.15);
        if profit < self.config.min_profit_threshold {
            return None;
        }

        let recommended_size = (self.config.usdc_size_per_trade / target_token.price)
            .min(market.liquidity / dec!(10));

        Some(Opportunity {
            id: Uuid::new_v4().to_string(),
            market_id: market.condition_id.clone(),
            market_question: market.question.clone(),
            strategy: StrategyType::Contrarian,
            side: Side::Buy,
            token_id: target_token.token_id.clone(),
            outcome: target_token.outcome.clone(),
            entry_price: target_token.price,
            expected_value: target_token.price + profit,
            profit_potential: profit,
            confidence: dec!(0.65),
            recommended_size,
            max_slippage_bps: 40,
            detected_at: Utc::now(),
            expires_at: Some(Utc::now() + ChronoDuration::hours(12)),
            metadata: OpportunityMetadata {
                yes_price: target_token.price,
                no_price: Decimal::ZERO,
                market_liquidity: market.liquidity,
                market_volume: market.volume,
                book_depth: Decimal::ZERO,
                z_score: None,
                crowd_sentiment: Some(*sentiment),
                spread_bps: None,
                imbalance: None,
            },
        })
    }

    fn detect_fav_longshot(&self, market: &Market) -> Option<Opportunity> {
        let yes_token = market
            .tokens
            .iter()
            .find(|t| t.outcome.to_lowercase() == "yes")?;
        let no_token = market
            .tokens
            .iter()
            .find(|t| t.outcome.to_lowercase() == "no")?;

        let longshot = if yes_token.price < no_token.price {
            yes_token
        } else {
            no_token
        };

        if longshot.price > dec!(0.15) || longshot.price < dec!(0.02) {
            return None;
        }

        let edge = dec!(0.03);
        let profit = edge;

        if profit < self.config.min_profit_threshold {
            return None;
        }

        let recommended_size = (self.config.usdc_size_per_trade / longshot.price)
            .min(market.liquidity / dec!(15));

        Some(Opportunity {
            id: Uuid::new_v4().to_string(),
            market_id: market.condition_id.clone(),
            market_question: market.question.clone(),
            strategy: StrategyType::FavLongshot,
            side: Side::Buy,
            token_id: longshot.token_id.clone(),
            outcome: longshot.outcome.clone(),
            entry_price: longshot.price,
            expected_value: longshot.price + edge,
            profit_potential: profit,
            confidence: dec!(0.65),
            recommended_size,
            max_slippage_bps: 50,
            detected_at: Utc::now(),
            expires_at: Some(Utc::now() + ChronoDuration::hours(24)),
            metadata: OpportunityMetadata {
                yes_price: yes_token.price,
                no_price: no_token.price,
                market_liquidity: market.liquidity,
                market_volume: market.volume,
                book_depth: Decimal::ZERO,
                z_score: None,
                crowd_sentiment: None,
                spread_bps: None,
                imbalance: None,
            },
        })
    }

    fn detect_correlated(&self, market_a: &Market, market_b: &Market) -> Option<Opportunity> {
        let question_a = market_a.question.to_lowercase();
        let question_b = market_b.question.to_lowercase();

        let shared_words: Vec<&str> = question_a
            .split_whitespace()
            .filter(|w| question_b.contains(w) && w.len() > 4)
            .collect();

        if shared_words.len() < 3 {
            return None;
        }

        let yes_a = market_a
            .tokens
            .iter()
            .find(|t| t.outcome.to_lowercase() == "yes")?;
        let yes_b = market_b
            .tokens
            .iter()
            .find(|t| t.outcome.to_lowercase() == "yes")?;

        let price_diff = (yes_a.price - yes_b.price).abs();

        if price_diff < dec!(0.10) {
            return None;
        }

        let (buy_token, buy_market) = if yes_a.price < yes_b.price {
            (yes_a, market_a)
        } else {
            (yes_b, market_b)
        };

        let profit = price_diff * dec!(0.4);
        if profit < self.config.min_profit_threshold {
            return None;
        }

        let min_liquidity = market_a.liquidity.min(market_b.liquidity);
        let recommended_size =
            (self.config.usdc_size_per_trade / buy_token.price).min(min_liquidity / dec!(10));

        Some(Opportunity {
            id: Uuid::new_v4().to_string(),
            market_id: buy_market.condition_id.clone(),
            market_question: format!(
                "Correlated: {} vs {}",
                truncate_str(&market_a.question, 40),
                truncate_str(&market_b.question, 40)
            ),
            strategy: StrategyType::Correlated,
            side: Side::Buy,
            token_id: buy_token.token_id.clone(),
            outcome: buy_token.outcome.clone(),
            entry_price: buy_token.price,
            expected_value: buy_token.price + price_diff,
            profit_potential: profit,
            confidence: dec!(0.55),
            recommended_size,
            max_slippage_bps: 40,
            detected_at: Utc::now(),
            expires_at: Some(Utc::now() + ChronoDuration::hours(6)),
            metadata: OpportunityMetadata {
                yes_price: yes_a.price,
                no_price: yes_b.price,
                market_liquidity: min_liquidity,
                market_volume: market_a.volume.min(market_b.volume),
                book_depth: Decimal::ZERO,
                z_score: None,
                crowd_sentiment: None,
                spread_bps: None,
                imbalance: None,
            },
        })
    }

    fn detect_liquidity_imbalance(&self, market: &Market) -> Option<Opportunity> {
        if market.tokens.is_empty() {
            return None;
        }

        let token = &market.tokens[0];
        let order_book = self.order_books.get(&token.token_id)?;

        let imbalance = order_book.imbalance();
        if imbalance.abs() < dec!(0.4) {
            return None;
        }

        let side = if imbalance > dec!(0.4) {
            Side::Sell
        } else {
            Side::Buy
        };

        let profit = imbalance.abs() * dec!(0.05);
        if profit < self.config.min_profit_threshold {
            return None;
        }

        let mid_price = order_book.mid_price()?;
        let recommended_size =
            (self.config.usdc_size_per_trade / mid_price).min(market.liquidity / dec!(10));

        Some(Opportunity {
            id: Uuid::new_v4().to_string(),
            market_id: market.condition_id.clone(),
            market_question: market.question.clone(),
            strategy: StrategyType::LiquidityImbalance,
            side,
            token_id: token.token_id.clone(),
            outcome: token.outcome.clone(),
            entry_price: mid_price,
            expected_value: mid_price + profit,
            profit_potential: profit,
            confidence: dec!(0.52),
            recommended_size,
            max_slippage_bps: 25,
            detected_at: Utc::now(),
            expires_at: Some(Utc::now() + ChronoDuration::minutes(30)),
            metadata: OpportunityMetadata {
                yes_price: token.price,
                no_price: Decimal::ZERO,
                market_liquidity: market.liquidity,
                market_volume: market.volume,
                book_depth: order_book.total_bid_depth() + order_book.total_ask_depth(),
                z_score: None,
                crowd_sentiment: None,
                spread_bps: order_book.spread_bps(),
                imbalance: Some(imbalance),
            },
        })
    }
}

fn truncate_str(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len.saturating_sub(3)])
    }
}
