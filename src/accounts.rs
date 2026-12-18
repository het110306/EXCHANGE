//! One shared cash balance and independent FIFO positions per account. Balances are split into available and held amounts.
use std::collections::{BTreeMap, VecDeque};
use std::num::NonZeroU64;

use crate::{PAISE_PER_TICK, Rejection};
use Rejection::{ArithmeticOverflow, InconsistentLedger};

pub type Trader = NonZeroU64;
pub type Amount = u128;
type Check<T> = Result<T, Rejection>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Balance {
    pub available: Amount,
    pub held: Amount,
}

impl Balance {
    pub fn total(&self) -> Amount {
        self.available + self.held
    }

    fn reserve(&mut self, size: Amount, insufficient: Rejection) -> Check<()> {
        self.available = self.available.checked_sub(size).ok_or(insufficient)?;
        self.held = self.held.checked_add(size).ok_or(ArithmeticOverflow)?;
        Ok(())
    }

    fn deliver(&mut self, size: Amount) -> Check<()> {
        self.held = self.held.checked_sub(size).ok_or(InconsistentLedger)?;
        Ok(())
    }

    fn receive(&mut self, size: Amount) -> Check<()> {
        self.available = self.available.checked_add(size).ok_or(ArithmeticOverflow)?;
        Ok(())
    }

    fn release(&mut self, size: Amount) -> Check<()> {
        self.deliver(size)?;
        self.receive(size)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Assets {
    pub cash: Amount,
    pub units: Amount,
}

impl Assets {
    pub fn add(&mut self, other: Assets) -> Check<()> {
        self.cash = self.cash.checked_add(other.cash).ok_or(ArithmeticOverflow)?;
        self.units = self.units.checked_add(other.units).ok_or(ArithmeticOverflow)?;
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CostLot {
    units: Amount,
    unit_paise: Amount,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Position {
    units: Balance,
    costs: VecDeque<CostLot>,
    realized: i128,
}

impl Position {
    fn cost(&self) -> Amount {
        self.costs.iter().map(|lot| lot.unit_paise * lot.units).sum()
    }

    fn acquire(&mut self, units: Amount, unit_paise: Amount) -> Check<()> {
        self.units.receive(units)?;
        if units > 0 {
            self.costs.push_back(CostLot { units, unit_paise });
        }
        Ok(())
    }

    fn sell(&mut self, units: Amount, unit_paise: Amount) -> Check<()> {
        self.units.deliver(units)?;
        let mut left = units;
        while left > 0 {
            let lot = self.costs.front_mut().ok_or(InconsistentLedger)?;
            let used = left.min(lot.units);
            let gain = (unit_paise as i128 - lot.unit_paise as i128) * used as i128;
            self.realized = self.realized.checked_add(gain).ok_or(ArithmeticOverflow)?;
            left -= used;
            lot.units -= used;
            if lot.units == 0 {
                self.costs.pop_front();
            }
        }
        Ok(())
    }

    fn view(&self, mark_paise: Option<Amount>) -> Holding {
        let units = self.units.total();
        let value = if units == 0 { Some(0) } else { mark_paise.map(|p| units * p) };
        let open_cost = self.cost();
        Holding {
            units: self.units,
            open_cost,
            realized: self.realized,
            unrealized: value.map(|v| v as i128 - open_cost as i128),
            value,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account<const N: usize = 1> {
    cash: Balance,
    positions: [Position; N],
    opening_value: Amount,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Holding {
    pub units: Balance,
    pub open_cost: Amount,
    pub realized: i128,
    pub unrealized: Option<i128>,
    pub value: Option<Amount>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Portfolio {
    pub cash: Balance,
    pub units: Balance,
    pub open_cost: Amount,
    pub realized: i128,
    pub unrealized: Option<i128>,
    pub equity: Option<Amount>,
}

impl Account {
    pub fn portfolio(&self, mark_ticks: Option<u32>) -> Portfolio {
        let p = self.positions[0].view(mark_ticks.map(|t| Amount::from(t) * PAISE_PER_TICK));
        Portfolio {
            cash: self.cash,
            units: p.units,
            open_cost: p.open_cost,
            realized: p.realized,
            unrealized: p.unrealized,
            equity: p.value.map(|v| self.cash.total() + v),
        }
    }
}

impl<const N: usize> Account<N> {
    pub(crate) fn cash(&self) -> Balance {
        self.cash
    }

    pub(crate) fn holding(&self, index: usize, mark_paise: Option<Amount>) -> Holding {
        self.positions[index].view(mark_paise)
    }

    pub(crate) fn reserve(&mut self, index: usize, hold: Assets) -> Check<()> {
        self.cash.reserve(hold.cash, Rejection::InsufficientFunds)?;
        self.positions[index].units.reserve(hold.units, Rejection::InsufficientInventory)
    }

    pub(crate) fn release(&mut self, index: usize, hold: Assets) -> Check<()> {
        self.cash.release(hold.cash)?;
        self.positions[index].units.release(hold.units)
    }
}

#[derive(Clone)]
pub(crate) struct Ledger<const N: usize = 1> {
    pub accounts: BTreeMap<Trader, Account<N>>,
    opening_cash: Amount,
    opening_units: [Amount; N],
}

impl<const N: usize> Default for Ledger<N> {
    fn default() -> Self {
        Self { accounts: BTreeMap::new(), opening_cash: 0, opening_units: [0; N] }
    }
}

impl<const N: usize> Ledger<N> {
    pub fn create(&mut self, trader: Trader, cash: Amount, opening: [(u64, u32); N], ticks: [Amount; N])
        -> Check<()>
    {
        if self.accounts.contains_key(&trader) {
            return Err(Rejection::DuplicateAccount);
        }
        let total_cash = self.opening_cash.checked_add(cash).ok_or(ArithmeticOverflow)?;
        if total_cash > (1 << 126) {
            return Err(ArithmeticOverflow);
        }
        let mut totals = self.opening_units;
        let mut account = Account {
            cash: Balance { available: cash, held: 0 },
            positions: std::array::from_fn(|_| Position::default()),
            opening_value: cash,
        };
        for (i, (units, basis)) in opening.into_iter().enumerate() {
            let units = Amount::from(units);
            totals[i] += units;
            if totals[i] > Amount::from(u64::MAX) {
                return Err(ArithmeticOverflow);
            }
            if (units == 0) != (basis == 0) {
                return Err(Rejection::InvalidBasis);
            }
            let cost = Amount::from(basis) * ticks[i];
            account.positions[i].acquire(units, cost)?;
            account.opening_value += units * cost;
        }
        self.accounts.insert(trader, account);
        self.opening_cash = total_cash;
        self.opening_units = totals;
        Ok(())
    }

    pub fn get_mut(&mut self, trader: Trader) -> Check<&mut Account<N>> {
        self.accounts.get_mut(&trader).ok_or(Rejection::UnknownAccount)
    }

    pub fn settle(&mut self, index: usize, buyer: Trader, seller: Trader, lots: u32, unit_paise: Amount)
        -> Check<()>
    {
        if buyer == seller {
            return Err(InconsistentLedger);
        }
        let units = Amount::from(lots);
        let buyer = self.get_mut(buyer)?;
        buyer.cash.deliver(units * unit_paise)?;
        buyer.positions[index].acquire(units, unit_paise)?;
        let seller = self.get_mut(seller)?;
        seller.positions[index].sell(units, unit_paise)?;
        seller.cash.receive(units * unit_paise)
    }

    pub fn reconcile(&self, mut holds: BTreeMap<Trader, [Assets; N]>) -> Check<()> {
        let mut total_cash = 0;
        let mut total_units = [0; N];
        for (&id, account) in &self.accounts {
            let expected = holds.remove(&id).unwrap_or([Assets::default(); N]);
            let cash = account.cash.total();
            total_cash += cash;
            if account.cash.held != expected.iter().map(|h| h.cash).sum::<Amount>() {
                return Err(InconsistentLedger);
            }
            let mut cost = 0;
            let mut realized = 0i128;
            for (i, pos) in account.positions.iter().enumerate() {
                let units = pos.units.total();
                total_units[i] += units;
                if pos.units.held != expected[i].units
                    || pos.costs.iter().map(|lot| lot.units).sum::<Amount>() != units
                {
                    return Err(InconsistentLedger);
                }
                cost += pos.cost();
                // Offsetting symbol gains can be much larger than net portfolio P&L.
                realized = realized.checked_add(pos.realized).ok_or(ArithmeticOverflow)?;
            }
            if (cash + cost) as i128 - account.opening_value as i128 != realized {
                return Err(InconsistentLedger);
            }
        }
        if !holds.is_empty() || total_cash != self.opening_cash || total_units != self.opening_units {
            return Err(InconsistentLedger);
        }
        Ok(())
    }

    pub(crate) fn canonical(&self) -> String {
        use std::fmt::Write;
        // Keep the original V1 layout for N=1. Subsequent slots have explicit tags.
        let mut out = format!("initial={}", self.opening_cash);
        for units in self.opening_units {
            write!(out, ",{units}").unwrap();
        }
        out.push(';');
        for (id, a) in &self.accounts {
            write!(out, "A,{id},{},{}", a.cash.available, a.cash.held).unwrap();
            for (i, p) in a.positions.iter().enumerate() {
                if i > 0 {
                    write!(out, "P,{i}").unwrap();
                }
                write!(out, ",{},{},{},{};", p.units.available, p.units.held,
                       p.realized, a.opening_value).unwrap();
                for lot in &p.costs {
                    write!(out, "L,{},{};", lot.units, lot.unit_paise).unwrap();
                }
            }
        }
        out
    }
}
