//! Fixed synthetic universe. Order IDs are global, prices and histories are local.
use crate::accounts::{Amount, Balance, Holding, Ledger, Trader};
use crate::funded::{execute, reconcile};
use crate::{Command, Disposition, Exchange, Rejection, Report, SequenceExhausted};

pub const N: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Instrument {
    Alpha,
    Beta,
    Gamma,
}

pub const SYMBOLS: [Instrument; N] = [Instrument::Alpha, Instrument::Beta, Instrument::Gamma];

impl Instrument {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Alpha => "ALPHA",
            Self::Beta => "BETA",
            Self::Gamma => "GAMMA",
        }
    }

    pub fn tick(self) -> Amount {
        match self {
            Self::Alpha => 5,
            Self::Beta => 10,
            Self::Gamma => 1,
        }
    }

    pub fn lookup(name: &str) -> Result<Self, Rejection> {
        SYMBOLS.into_iter().find(|s| s.symbol() == name).ok_or(Rejection::UnknownInstrument)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Execution {
    pub maker: u64,
    pub taker: u64,
    pub lots: u32,
    pub ticks: u32,
}

#[derive(Clone, Default)]
struct Market {
    book: Exchange,
    history: Vec<Execution>,
}

pub struct Portfolio {
    pub cash: Balance,
    pub positions: [Holding; N],
    pub realized: i128,
    pub unrealized: Option<i128>,
    pub equity: Option<Amount>,
}

#[derive(Clone, Default)]
pub struct MultiSession {
    markets: [Market; N],
    ledger: Ledger<N>,
    started: bool,
    sequence: u64,
}

impl MultiSession {
    pub fn create(&mut self, owner: Trader, cash: Amount, positions: [(u64, u32); N])
        -> Result<(), Rejection>
    {
        if self.started {
            return Err(Rejection::AlreadyStarted);
        }
        self.ledger.create(owner, cash, positions, SYMBOLS.map(Instrument::tick))
    }

    pub fn start(&mut self) -> Result<(), Rejection> {
        if self.started {
            return Err(Rejection::AlreadyStarted);
        }
        self.started = true;
        Ok(())
    }

    /// Last processed trading command, including risk rejections. Reads do not advance it.
    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    pub fn book(&self, symbol: Instrument) -> &Exchange {
        &self.markets[symbol as usize].book
    }

    pub fn history(&self, symbol: Instrument) -> &[Execution] {
        &self.markets[symbol as usize].history
    }

    pub fn mark(&self, symbol: Instrument) -> Option<u32> {
        self.history(symbol).last().map(|trade| trade.ticks)
    }

    pub fn traders(&self) -> impl Iterator<Item = Trader> + '_ {
        self.ledger.accounts.keys().copied()
    }

    pub fn portfolio(&self, owner: Trader) -> Result<Portfolio, Rejection> {
        let a = self.ledger.accounts.get(&owner).ok_or(Rejection::UnknownAccount)?;
        let positions = SYMBOLS.map(|s| {
            let mark = self.mark(s).map(|price| Amount::from(price) * s.tick());
            a.holding(s as usize, mark)
        });
        // Option::sum propagates a missing mark for any open position.
        let value: Option<Amount> = positions.iter().map(|p| p.value).sum();
        Ok(Portfolio {
            cash: a.cash(),
            equity: value.map(|v| a.cash().total() + v),
            realized: positions.iter().map(|p| p.realized).sum(),
            unrealized: positions.iter().map(|p| p.unrealized).sum(),
            positions,
        })
    }

    pub fn process(&mut self, input: Result<(Instrument, Command), Rejection>)
        -> Result<Report, SequenceExhausted>
    {
        let sequence = self.sequence.checked_add(1).ok_or(SequenceExhausted)?;
        self.sequence = sequence;
        let reject = |reason| Report {
            sequence, trades: Vec::new(), disposition: Disposition::Rejected(reason),
        };
        let (symbol, command) = match input {
            Err(reason) => return Ok(reject(reason)),
            Ok(_) if !self.started => return Ok(reject(Rejection::NotStarted)),
            Ok(pair) => pair,
        };

        let mut candidate = self.clone();
        let index = symbol as usize;
        let market = &mut candidate.markets[index];
        let report = match execute(&mut candidate.ledger, &mut market.book, index, symbol.tick(),
                                   sequence, command) {
            Ok(report) => report,
            Err(reason) => return Ok(reject(reason)),
        };
        for trade in &report.trades {
            market.history.push(Execution {
                maker: trade.maker, taker: trade.taker,
                lots: trade.lots, ticks: trade.price.0.get(),
            });
        }
        let books = SYMBOLS.map(|s| (candidate.book(s), s.tick()));
        if let Err(reason) = reconcile(&candidate.ledger, books) {
            return Ok(reject(reason));
        }
        *self = candidate;
        Ok(report)
    }

    pub fn canonical(&self) -> String {
        use std::fmt::Write;
        let mut out = format!("multi1;seq={};started={};", self.sequence, self.started);
        for s in SYMBOLS {
            write!(out, "{},{};{}", s.symbol(), s.tick(), self.book(s).canonical()).unwrap();
            for t in self.history(s) {
                write!(out, "F,{},{},{},{};", t.maker, t.taker, t.lots, t.ticks).unwrap();
            }
        }
        out.push_str(&self.ledger.canonical());
        out
    }
}
