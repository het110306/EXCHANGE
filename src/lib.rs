//! Single-writer SIM exchange. Only the adapter knows about text or I/O.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::num::{NonZeroU32, NonZeroU64};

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

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Limit(LimitOrder),
    Cancel { trader: NonZeroU64, target: NonZeroU64 },
}

#[derive(Debug, PartialEq, Eq)]
pub struct RestingOrder {
    pub id: u64,
    pub trader: NonZeroU64,
    pub remaining: u32,
}

pub type Levels = BTreeMap<PriceTicks, VecDeque<RestingOrder>>;

#[derive(Debug, PartialEq, Eq)]
pub struct Trade {
    pub maker: u64,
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
}

#[derive(Debug, PartialEq, Eq)]
pub enum Disposition {
    Filled,
    Cancelled { target: u64, lots: u32 },
    Rested(u32),
    ExpiredSelfTrade(u32),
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

#[derive(Default)]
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
        self.last_sequence = sequence;
        let mut trades = Vec::new();
        let disposition = match command {
            Ok(Command::Limit(order)) => self.match_limit(sequence, order, &mut trades),
            Ok(Command::Cancel { trader, target }) => self.cancel(trader, target.get()),
            Err(reason) => Disposition::Rejected(reason),
        };
        debug_assert!(self.index_consistent());
        Ok(Report { sequence, trades, disposition })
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

    fn match_limit(&mut self, id: u64, order: LimitOrder, trades: &mut Vec<Trade>) -> Disposition {
        let mut incoming = RestingOrder {
            id,
            trader: order.trader,
            remaining: order.lots.0.get(),
        };
        let (same, opposite) = match order.side {
            Side::Buy => (&mut self.bids, &mut self.asks),
            Side::Sell => (&mut self.asks, &mut self.bids),
        };

        while incoming.remaining > 0 {
            let best = match order.side {
                Side::Buy => opposite.first_entry(),
                Side::Sell => opposite.last_entry(),
            };
            let Some(mut level) = best else { break };
            let price = *level.key();
            let crosses = match order.side {
                Side::Buy => price <= order.limit,
                Side::Sell => price >= order.limit,
            };
            if !crosses {
                break;
            }

            let queue = level.get_mut();
            let maker = queue.front_mut().expect("empty levels are pruned after each fill");
            if maker.trader == incoming.trader {
                return Disposition::ExpiredSelfTrade(incoming.remaining);
            }

            // The minimum bounds both subtractions. A partial maker never moves.
            let lots = incoming.remaining.min(maker.remaining);
            trades.push(Trade { maker: maker.id, taker: id, lots, price });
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
        } else {
            self.live.insert(id, (order.side, order.limit));
            same.entry(order.limit).or_default().push_back(incoming);
            Disposition::Rested(remaining)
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
