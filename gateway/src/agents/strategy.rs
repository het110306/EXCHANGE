//! Only the current book, past prints, own position and local random stream
//! enter a decision. No mutable exchange, clock or other accounts are exposed.
use exchange::{Command, LimitOrder, Lots, PriceTicks, Side};
use exchange::accounts::Trader;
use exchange::multi::{Instrument, MultiSession};
use std::num::NonZeroU32;
use super::{Agent, Config, Profile, BASIS};

pub struct Random(pub u64);

impl Random {
    // SplitMix64. Wrapping is deliberate only inside the generator.
    pub fn draw(&mut self, range: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        (z ^ (z >> 31)) % range
    }
}

const LEVELS: i64 = 48;

/// Deep-profile ALPHA quotes. A second private stream leaves the draws behind every
/// ordinary decision exactly where they were.
pub struct Ladder {
    rng: Random,
    hump: i64,
}

impl Ladder {
    pub fn new(seed: u32, i: usize) -> Self {
        let mut rng = Random(((u64::from(seed)<<32) | (i+1) as u64) ^ 0x6c61646465720000);
        let hump = 8 + rng.draw(17) as i64;
        Self { rng, hump }
    }

    // Thin at the touch, deepest at the hump, tapering to the outer edge.
    fn shape(&self, x: i64, edge: i64) -> i64 {
        if x<=self.hump { 2 + 8*x/self.hump } else { 10 - 7*(x-self.hump)/(edge-self.hump) }
    }

    /// Always takes the same number of draws, whatever the book looks like.
    pub(super) fn quote(&mut self, trader: Trader, center: i64, d: i64) -> Vec<Command> {
        let edge = d+LEVELS-1;
        let mut orders = vec![];
        for x in d..=edge {
            for (side,price) in [(Side::Buy,center-x),(Side::Sell,center+x)] {
                let noise = 50 + self.rng.draw(101) as i64;
                let block = if self.rng.draw(12)==0 {4} else {1};
                let lots = (self.shape(x,edge)*noise*block/100).max(1) as u32;
                // Skip prices below one tick. Clamping would pile the tail onto one level.
                if let Some(limit) = u32::try_from(price).ok().and_then(NonZeroU32::new) {
                    orders.push(Command::Limit(LimitOrder { trader, side,
                        lots: Lots(lots.try_into().unwrap()), limit: PriceTicks(limit) }));
                }
            }
        }
        orders
    }
}

fn inventory_shift(inventory: i64, skew: u32, p: Profile) -> i64 {
    (inventory-p.units as i64)*skew as i64/(10*p.scale)
}

pub struct Observation {
    bid: Option<i64>,
    ask: Option<i64>,
    last: Option<i64>,
    inventory: i64,
    prices: Vec<i64>,
}

impl Observation {
    pub fn read(e: &MultiSession, s: Instrument, a: &Agent, window: usize) -> Self {
        let book = e.book(s);
        Self {
            bid: book.bids().keys().next_back().map(|p| p.0.get() as i64),
            ask: book.asks().keys().next().map(|p| p.0.get() as i64),
            last: e.mark(s).map(i64::from),
            inventory: e.portfolio(a.id).unwrap().positions[s as usize].units.total() as i64,
            prices: e.history(s).iter().rev().take(window).map(|t| i64::from(t.ticks)).collect(),
        }
    }
}

fn reversion(prices: &[i64], threshold: u32) -> Option<bool> {
    // |z| >= threshold/100. Widen before squaring and avoid a floating point decision.
    let n = prices.len() as i128;
    let sum: i128 = prices.iter().map(|&p| p as i128).sum();
    let squares: i128 = prices.iter().map(|&p| (p as i128).pow(2)).sum();
    let diff = n * prices[0] as i128 - sum;
    let var = n*squares - sum*sum;
    (var > 0 && diff != 0 && diff*diff*10000 >= var*(threshold as i128).pow(2))
        .then_some(diff < 0)
}

impl Agent {
    pub fn decide(&mut self, s: Instrument, o: Observation, cfg: &Config) -> Vec<Command> {
        let trader = self.id;
        let q = 1 + self.rng.draw(self.size as u64) as u32;
        let lots = Lots(q.try_into().unwrap());
        let limit = |buy: bool, p: i64| Command::Limit(LimitOrder {
            trader, lots, side: if buy { Side::Buy } else { Side::Sell },
            limit: PriceTicks((p.clamp(1, u32::MAX as i64) as u32).try_into().unwrap()),
        });
        let base = BASIS[s as usize] as i64;
        let reference = o.last.unwrap_or(base);
        let market = |buy| if buy {
            let budget = (o.ask.unwrap_or(reference)+5) as u128 * s.tick() * q as u128;
            Command::MarketBuy { trader, lots, budget_paise: budget.try_into().unwrap() }
        } else {
            Command::MarketSell { trader, lots }
        };
        let random_buy = self.rng.draw(2) == 0;
        let d = self.parameter as i64;
        let full = o.prices.len() == cfg.window as usize;
        match self.family {
            0 => {
                let mid = o.bid.zip(o.ask).map(|(b,a)| (a+b)/2).unwrap_or(reference);
                let center = (mid - inventory_shift(o.inventory,cfg.skew,self.profile))
                    .clamp(d+1, u32::MAX as i64-d);
                if let Some(ladder) = self.ladder.as_mut().filter(|_|s==Instrument::Alpha) {
                    return ladder.quote(trader,center,d);
                }
                vec![limit(true, center-d), limit(false, center+d)]
            }
            1 if full => {
                let trend = o.prices[0] - o.prices.last().unwrap();
                if trend.abs() >= d { vec![market(trend>0)] } else { vec![] }
            }
            2 if full => reversion(&o.prices, self.parameter).map(market).into_iter().collect(),
            3 => {
                if self.rng.draw(100) < d as u64 {
                    vec![market(random_buy)]
                } else {
                    let offset = self.rng.draw(9) as i64 - 4;
                    vec![limit(random_buy, reference+offset)]
                }
            }
            4 => {
                let value = base + self.bias;
                if (value-reference).abs() < d { return vec![]; }
                let buy = value>reference;
                // Cross at most to this trader's valuation, including on a thin book.
                vec![limit(buy, value)]
            }
            5 => vec![market(self.rng.draw(100)<d as u64)],
            _ => vec![],
        }
    }
}

#[test]
fn deviation_uses_population_variance_and_ignores_flat_windows() {
    assert_eq!(reversion(&[8,10,10,10],100),Some(true));
    assert_eq!(reversion(&[12,10,10,10],100),Some(false));
    assert_eq!(reversion(&[10;8],100),None);
    assert_eq!(reversion(&[11,9,9,11],101),None);
}
