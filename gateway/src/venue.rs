//! Protocol-independent setup and aggregation for the local two-trader laboratory.
use std::collections::BTreeMap;

use exchange::accounts::Trader;
use exchange::multi::{Instrument, MultiSession};
use exchange::Levels;

pub const DEMO: &str = "gateway-demo-v1";

pub fn demo() -> MultiSession {
    funded(0)
}

pub fn funded(count: u64) -> MultiSession {
    funded_with(count, crate::agents::OLD)
}

pub fn funded_with(count: u64, profile: crate::agents::Profile) -> MultiSession {
    let mut engine = MultiSession::default();
    engine.create(Trader::new(1).unwrap(), 100_000, [(0, 0); 3]).unwrap();
    engine.create(Trader::new(2).unwrap(), 100_000,
                  [(20, 1800), (20, 700), (20, 1500)]).unwrap();
    for n in 0..count {
        engine.create(Trader::new(3+n).unwrap(), profile.cash,
                      crate::agents::BASIS.map(|p| (profile.units, p))).unwrap();
    }
    engine.start().unwrap();
    engine
}

type Sizes = BTreeMap<u32, u128>;

fn aggregate(levels: &Levels) -> Sizes {
    levels.iter().map(|(p, orders)| {
        let lots = orders.iter().map(|o| u128::from(o.remaining)).sum();
        (p.0.get(), lots)
    }).collect()
}

pub struct Depth {
    pub bids: Sizes,
    pub asks: Sizes,
}

impl Depth {
    pub fn read(engine: &MultiSession, symbol: Instrument) -> Self {
        let book = engine.book(symbol);
        Self { bids: aggregate(book.bids()), asks: aggregate(book.asks()) }
    }

    /// Absolute replacements, including tombstones for deleted prices.
    pub fn changes(&self, old: &Self) -> Vec<(&'static str, u32, u128)> {
        let mut changes = vec![];
        for (side, before, after) in [("buy", &old.bids, &self.bids),
                                      ("sell", &old.asks, &self.asks)] {
            for (&price, &lots) in after {
                if before.get(&price) != Some(&lots) {
                    changes.push((side, price, lots));
                }
            }
            for &price in before.keys() {
                if !after.contains_key(&price) {
                    changes.push((side, price, 0));
                }
            }
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_changes_include_erasures_and_wide_totals() {
        let size = u128::from(u32::MAX) * 2;
        let a = Depth { bids: Sizes::from([(20, 1), (19, 2)]), asks: Sizes::from([(30, 10)]) };
        let b = Depth { bids: Sizes::from([(19, size)]), asks: Sizes::from([(30, 10), (31, 1)]) };
        assert_eq!(b.changes(&a), [("buy", 19, size), ("buy", 20, 0), ("sell", 31, 1)]);
        assert!(a.changes(&a).is_empty());
    }
}
