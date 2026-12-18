//! Single-writer SIM exchange. Only the adapter knows about text or I/O.

pub mod accounts;
pub mod funded;
pub mod multi;
pub mod journal;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::num::{NonZeroU32, NonZeroU64, NonZeroU128};

const PAISE_PER_TICK: u128 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PriceTicks(pub NonZeroU32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lots(pub NonZeroU32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitOrder {
    pub trader: NonZeroU64,
    pub side: Side,
    pub lots: Lots,
    pub limit: PriceTicks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Limit(LimitOrder),
    MarketBuy { trader: NonZeroU64, lots: Lots, budget_paise: NonZeroU128 },
    MarketSell { trader: NonZeroU64, lots: Lots },
    Cancel { trader: NonZeroU64, target: NonZeroU64 },
}

// A market buy can spend its last paise, so its working budget may be zero.
enum Terms {
    Limit(Side, PriceTicks),
    MarketBuy { unspent: u128, tick: u128 },
    MarketSell,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestingOrder {
    pub id: u64,
    pub trader: NonZeroU64,
    pub remaining: u32,
}

pub type Levels = BTreeMap<PriceTicks, VecDeque<RestingOrder>>;

#[derive(Debug, PartialEq, Eq)]
pub struct Trade {
    pub maker: u64,
    pub maker_trader: NonZeroU64,
    pub taker: u64,
    pub lots: u32,
    pub price: PriceTicks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Syntax,
    InvalidInteger,
    OutOfRange,
    ZeroValue,
    UnknownOrder,
    NotOwner,
    NotStarted,
    AlreadyStarted,
    DuplicateAccount,
    UnknownAccount,
    UnknownInstrument,
    InvalidBasis,
    InsufficientFunds,
    InsufficientInventory,
    ArithmeticOverflow,
    InconsistentLedger,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Disposition {
    Filled,
    Cancelled { target: u64, lots: u32 },
    Rested(u32),
    ExpiredSelfTrade(u32),
    ExpiredNoLiquidity(u32),
    ExpiredBudget(u32),
    Rejected(Rejection),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub sequence: u64,
    pub trades: Vec<Trade>,
    pub disposition: Disposition,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SequenceExhausted;

#[derive(Clone, Default)]
pub struct Exchange {
    last_sequence: u64,
    bids: Levels,
    asks: Levels,
    // Never used for priority. Queue offsets would go stale on every front removal.
    live: HashMap<u64, (Side, PriceTicks)>,
}

impl Exchange {
    pub fn bids(&self) -> &Levels {
        &self.bids
    }

    pub fn asks(&self) -> &Levels {
        &self.asks
    }

    /// Every submission takes a sequence, even when validation failed.
    pub fn submit(
        &mut self,
        command: Result<LimitOrder, Rejection>,
    ) -> Result<Report, SequenceExhausted> {
        self.process(command.map(Command::Limit))
    }

    pub fn process(
        &mut self,
        command: Result<Command, Rejection>,
    ) -> Result<Report, SequenceExhausted> {
        let sequence = self.last_sequence.checked_add(1).ok_or(SequenceExhausted)?;
        Ok(self.process_at(sequence, PAISE_PER_TICK, command))
    }

    // A venue assigns one sequence across all books. It may skip numbers in this book.
    fn process_at(&mut self, sequence: u64, tick: u128, command: Result<Command, Rejection>) -> Report {
        debug_assert!(sequence > self.last_sequence);
        self.last_sequence = sequence;
        let mut trades = Vec::new();
        let disposition = match command {
            Ok(Command::Limit(order)) => self.match_order(
                sequence, order.trader, order.lots, Terms::Limit(order.side, order.limit), &mut trades,
            ),
            Ok(Command::MarketBuy { trader, lots, budget_paise }) => self.match_order(
                sequence, trader, lots, Terms::MarketBuy { unspent: budget_paise.get(), tick }, &mut trades,
            ),
            Ok(Command::MarketSell { trader, lots }) => {
                self.match_order(sequence, trader, lots, Terms::MarketSell, &mut trades)
            }
            Ok(Command::Cancel { trader, target }) => self.cancel(trader, target.get()),
            Err(reason) => Disposition::Rejected(reason),
        };
        debug_assert!(self.index_consistent());
        Report { sequence, trades, disposition }
    }

    fn index_consistent(&self) -> bool {
        let mut count = 0;
        for (side, levels) in [(Side::Buy, &self.bids), (Side::Sell, &self.asks)] {
            for (&price, queue) in levels {
                if queue.is_empty() {
                    return false;
                }
                for order in queue {
                    if self.live.get(&order.id) != Some(&(side, price)) {
                        return false;
                    }
                    count += 1;
                }
            }
        }
        count == self.live.len()
    }

    fn cancel(&mut self, trader: NonZeroU64, target: u64) -> Disposition {
        let Some(&(side, price)) = self.live.get(&target) else {
            return Disposition::Rejected(Rejection::UnknownOrder);
        };
        let levels = match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        };
        let queue = levels.get_mut(&price).expect("indexed level must exist");
        let position = queue.iter().position(|o| o.id == target)
            .expect("indexed order must be live");
        if queue[position].trader != trader {
            return Disposition::Rejected(Rejection::NotOwner);
        }
        // Ordered removal keeps the relative priority of every survivor.
        let removed = queue.remove(position).expect("position was just located");
        if queue.is_empty() {
            levels.remove(&price);
        }
        self.live.remove(&target);
        Disposition::Cancelled { target, lots: removed.remaining }
    }

    fn match_order(
        &mut self,
        id: u64,
        trader: NonZeroU64,
        lots: Lots,
        mut terms: Terms,
        trades: &mut Vec<Trade>,
    ) -> Disposition {
        let mut incoming = RestingOrder { id, trader, remaining: lots.0.get() };
        let side = match terms {
            Terms::Limit(side, _) => side,
            Terms::MarketBuy { .. } => Side::Buy,
            Terms::MarketSell => Side::Sell,
        };
        let (same, opposite) = match side {
            Side::Buy => (&mut self.bids, &mut self.asks),
            Side::Sell => (&mut self.asks, &mut self.bids),
        };

        while incoming.remaining > 0 {
            let best = match side {
                Side::Buy => opposite.first_entry(),
                Side::Sell => opposite.last_entry(),
            };
            let Some(mut level) = best else { break };
            let price = *level.key();
            if let Terms::Limit(_, limit) = terms {
                let crosses = match side {
                    Side::Buy => price <= limit,
                    Side::Sell => price >= limit,
                };
                if !crosses {
                    break;
                }
            }

            let queue = level.get_mut();
            let maker = queue.front_mut().expect("empty levels are pruned after each fill");
            if maker.trader == incoming.trader {
                return Disposition::ExpiredSelfTrade(incoming.remaining);
            }

            // The minimum bounds both subtractions. A partial maker never moves.
            let mut lots = incoming.remaining.min(maker.remaining);
            if let Terms::MarketBuy { unspent, tick } = &mut terms {
                // At most 10 * u32::MAX² paise per fill. Cap before narrowing.
                let unit_cost = u128::from(price.0.get()) * *tick;
                let affordable = *unspent / unit_cost;
                if affordable == 0 {
                    return Disposition::ExpiredBudget(incoming.remaining);
                }
                lots = u32::try_from(affordable.min(u128::from(lots))).expect("bounded by lots");
                *unspent -= unit_cost * u128::from(lots);
            }
            trades.push(Trade {
                maker: maker.id,
                maker_trader: maker.trader,
                taker: id,
                lots,
                price,
            });
            incoming.remaining -= lots;
            maker.remaining -= lots;
            if maker.remaining == 0 {
                self.live.remove(&maker.id);
                queue.pop_front();
            }
            if queue.is_empty() {
                level.remove();
            }
        }

        let remaining = incoming.remaining;
        if remaining == 0 {
            Disposition::Filled
        } else if let Terms::Limit(_, limit) = terms {
            self.live.insert(id, (side, limit));
            same.entry(limit).or_default().push_back(incoming);
            Disposition::Rested(remaining)
        } else {
            Disposition::ExpiredNoLiquidity(remaining)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a13_sequence_exhaustion_stops_before_matching() {
        let mut exchange = Exchange { last_sequence: u64::MAX - 1, ..Exchange::default() };
        let bid = LimitOrder {
            trader: NonZeroU64::new(1).unwrap(),
            side: Side::Buy,
            lots: Lots(NonZeroU32::new(1).unwrap()),
            limit: PriceTicks(NonZeroU32::new(99).unwrap()),
        };
        let report = exchange.submit(Ok(bid)).unwrap();
        assert_eq!(report.sequence, u64::MAX);
        assert!(report.trades.is_empty());
        assert_eq!(report.disposition, Disposition::Rested(1));
        let ask = LimitOrder { side: Side::Sell, trader: NonZeroU64::new(2).unwrap(), ..bid };
        assert_eq!(exchange.submit(Ok(ask)), Err(SequenceExhausted));
        assert_eq!(exchange.last_sequence, u64::MAX);
        assert_eq!(exchange.bids.len(), 1);
        assert_eq!(exchange.bids[&bid.limit], [RestingOrder {
            id: u64::MAX, trader: bid.trader, remaining: 1,
        }]);
        assert!(exchange.asks.is_empty());
    }
}

impl Exchange {
    /// V1 canonical state. The live index is derived from the queues and validated separately.
    pub fn canonical(&self) -> String {
        use std::fmt::Write;
        let mut out = format!("seq={};", self.last_sequence);
        for (tag, levels) in [("B", &self.bids), ("S", &self.asks)] {
            for (price, queue) in levels {
                for order in queue {
                    write!(out, "{tag},{},{},{},{};", price.0, order.id, order.trader,
                           order.remaining).unwrap();
                }
            }
        }
        out
    }
}
