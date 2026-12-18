//! Transaction boundary around the Phase 1 matcher and the SIM ledger.
use std::collections::BTreeMap;

use crate::accounts::{Account, Amount, Assets, Ledger, Trader};
use crate::{Command, Disposition, Exchange, PAISE_PER_TICK, PriceTicks, Rejection,
            Report, SequenceExhausted, Side};

fn obligation(side: Side, lots: u32, price: PriceTicks, tick: Amount) -> Assets {
    let units = Amount::from(lots);
    match side {
        Side::Buy => Assets {
            cash: units * Amount::from(price.0.get()) * tick,
            units: 0,
        },
        Side::Sell => Assets { cash: 0, units },
    }
}

enum Pending {
    Order { owner: Trader, side: Side, initial: Assets, limit: Option<PriceTicks> },
    Cancel { owner: Trader, target: u64 },
}

#[derive(Clone, Default)]
pub struct FundedSession {
    book: Exchange,
    ledger: Ledger,
    started: bool,
    mark: Option<u32>,
}

impl FundedSession {
    pub fn create(&mut self, trader: Trader, cash: Amount, units: u64, basis_ticks: u32)
        -> Result<(), Rejection>
    {
        if self.started {
            return Err(Rejection::AlreadyStarted);
        }
        self.ledger.create(trader, cash, [(units, basis_ticks)], [PAISE_PER_TICK])
    }

    pub fn start(&mut self) -> Result<(), Rejection> {
        if self.started {
            return Err(Rejection::AlreadyStarted);
        }
        self.started = true;
        Ok(())
    }

    pub fn book(&self) -> &Exchange {
        &self.book
    }

    pub fn accounts(&self) -> &BTreeMap<Trader, Account> {
        &self.ledger.accounts
    }

    pub fn mark_ticks(&self) -> Option<u32> {
        self.mark
    }

    pub fn process(&mut self, input: Result<Command, Rejection>)
        -> Result<Report, SequenceExhausted>
    {
        let command = match input {
            Err(error) => return self.book.process(Err(error)),
            Ok(_) if !self.started => return self.book.process(Err(Rejection::NotStarted)),
            Ok(command) => command,
        };
        // Only the candidate can see tentative fills. All errors advance the original
        // sequencer exactly once without copying tentative changes back.
        let mut candidate = self.clone();
        let sequence = self.book.last_sequence.checked_add(1).ok_or(SequenceExhausted)?;
        let result = execute(&mut candidate.ledger, &mut candidate.book, 0, PAISE_PER_TICK,
                             sequence, command).and_then(|report| {
            reconcile(&candidate.ledger, [(&candidate.book, PAISE_PER_TICK)])?;
            Ok(report)
        });
        match result {
            Ok(report) => {
                if let Some(last) = report.trades.last() {
                    candidate.mark = Some(last.price.0.get());
                }
                *self = candidate;
                Ok(report)
            }
            Err(error) => self.book.process(Err(error)),
        }
    }
}

// The caller owns a private candidate and commits only after cross-book reconciliation.
pub(crate) fn execute<const N: usize>(
    ledger: &mut Ledger<N>, book: &mut Exchange, index: usize,
    tick: Amount, sequence: u64, command: Command,
) -> Result<Report, Rejection> {
    let pending = reserve(ledger, index, tick, command)?;
    let old_level = match pending {
        Pending::Cancel { target, .. } => book.live.get(&target).copied(),
        _ => None,
    };
    let report = book.process_at(sequence, tick, Ok(command));
    if let Disposition::Rejected(reason) = report.disposition {
        return Err(reason);
    }
    let (owner, side, initial, limit) = match pending {
        Pending::Order { owner, side, initial, limit } => (owner, side, initial, limit),
        Pending::Cancel { owner, .. } => {
            let Disposition::Cancelled { lots, .. } = report.disposition else {
                return Err(Rejection::InconsistentLedger);
            };
            let (side, price) = old_level.ok_or(Rejection::InconsistentLedger)?;
            ledger.get_mut(owner)?.release(index, obligation(side, lots, price, tick))?;
            return Ok(report);
        }
    };
    let mut committed = Assets::default();
    for trade in &report.trades {
        let (buyer, seller) = match side {
            Side::Buy => (owner, trade.maker_trader),
            Side::Sell => (trade.maker_trader, owner),
        };
        let unit_paise = Amount::from(trade.price.0.get()) * tick;
        ledger.settle(index, buyer, seller, trade.lots, unit_paise)?;
        committed.add(obligation(side, trade.lots, trade.price, tick))?;
    }
    if let Disposition::Rested(lots) = report.disposition {
        committed.add(obligation(side, lots, limit.ok_or(Rejection::InconsistentLedger)?, tick))?;
    }
    ledger.get_mut(owner)?.release(index, Assets {
        cash: initial.cash.checked_sub(committed.cash).ok_or(Rejection::InconsistentLedger)?,
        units: initial.units.checked_sub(committed.units).ok_or(Rejection::InconsistentLedger)?,
    })?;
    Ok(report)
}

fn reserve<const N: usize>(ledger: &mut Ledger<N>, index: usize, tick: Amount, command: Command)
    -> Result<Pending, Rejection>
{
    let (owner, side, initial, limit) = match command {
        Command::Limit(o) => (
            o.trader, o.side, obligation(o.side, o.lots.0.get(), o.limit, tick), Some(o.limit),
        ),
        Command::MarketBuy { trader, budget_paise, .. } => {
            (trader, Side::Buy, Assets { cash: budget_paise.get(), units: 0 }, None)
        }
        Command::MarketSell { trader, lots } => {
            (trader, Side::Sell, Assets { cash: 0, units: lots.0.get().into() }, None)
        }
        Command::Cancel { trader, target } => {
            ledger.get_mut(trader)?;
            return Ok(Pending::Cancel { owner: trader, target: target.get() });
        }
    };
    ledger.get_mut(owner)?.reserve(index, initial)?;
    Ok(Pending::Order { owner, side, initial, limit })
}

pub(crate) fn reconcile<const N: usize>(ledger: &Ledger<N>, books: [(&Exchange, Amount); N])
    -> Result<(), Rejection>
{
    let mut holds: BTreeMap<Trader, [Assets; N]> = BTreeMap::new();
    for (i, (book, tick)) in books.into_iter().enumerate() {
        for (side, levels) in [(Side::Buy, book.bids()), (Side::Sell, book.asks())] {
            for (&price, queue) in levels {
                for order in queue {
                    let owner = holds.entry(order.trader).or_insert([Assets::default(); N]);
                    owner[i].add(obligation(side, order.remaining, price, tick))?;
                }
            }
        }
    }
    ledger.reconcile(holds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LimitOrder, Lots};

    #[test]
    fn a_failure_on_the_second_fill_rolls_back_the_whole_sweep() {
        let mut s = FundedSession::default();
        for id in 1..=3 {
            s.create(Trader::new(id).unwrap(), 1000, 1, 100).unwrap();
        }
        s.start().unwrap();
        for id in 1..=2 {
            let sell = LimitOrder {
                trader: Trader::new(id).unwrap(),
                side: Side::Sell,
                lots: Lots(1.try_into().unwrap()),
                limit: PriceTicks(100.try_into().unwrap()),
            };
            s.process(Ok(Command::Limit(sell))).unwrap();
        }
        // Inject a missing second counterparty after the book has accepted both asks.
        let missing = Trader::new(2).unwrap();
        let removed = s.ledger.accounts.remove(&missing).unwrap();
        let before = s.clone();
        let sweep = Command::MarketBuy {
            trader: Trader::new(3).unwrap(),
            lots: Lots(2.try_into().unwrap()),
            budget_paise: 1000.try_into().unwrap(),
        };
        let failed = s.process(Ok(sweep)).unwrap();
        assert_eq!(failed.disposition, Disposition::Rejected(Rejection::UnknownAccount));
        assert!(failed.trades.is_empty());
        assert_eq!(s.mark, None);
        assert_eq!(s.ledger.accounts, before.ledger.accounts);
        assert_eq!(s.book.bids, before.book.bids);
        assert_eq!(s.book.asks, before.book.asks);
        assert_eq!(s.book.live, before.book.live);
        s.ledger.accounts.insert(missing, removed);
        let retry = s.process(Ok(sweep)).unwrap();
        assert_eq!(retry.sequence, 4);
        assert_eq!(retry.trades.len(), 2);
    }
}

impl FundedSession {
    pub fn canonical(&self) -> String {
        format!("started={};mark={};{}{}", self.started, self.mark.unwrap_or(0),
                self.book.canonical(), self.ledger.canonical())
    }
}
