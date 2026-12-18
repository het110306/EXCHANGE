//! SIM accounts. Balances are split into available and held amounts.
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    cash: Balance,
    units: Balance,
    costs: VecDeque<CostLot>,
    realized: i128,
    opening_value: Amount,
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
    fn open(cash: Amount, units: Amount, basis_ticks: u32) -> Check<Self> {
        if (units == 0) != (basis_ticks == 0) {
            return Err(Rejection::InvalidBasis);
        }
        let unit_paise = Amount::from(basis_ticks) * PAISE_PER_TICK;
        let mut costs = VecDeque::new();
        if units > 0 {
            costs.push_back(CostLot { units, unit_paise });
        }
        Ok(Self {
            cash: Balance { available: cash, held: 0 },
            units: Balance { available: units, held: 0 },
            costs,
            realized: 0,
            opening_value: cash + units * unit_paise,
        })
    }

    fn cost(&self) -> Amount {
        self.costs.iter().map(|lot| lot.unit_paise * lot.units).sum()
    }

    pub fn portfolio(&self, mark_ticks: Option<u32>) -> Portfolio {
        let open_cost = self.cost();
        let units = self.units.total();
        let value = if units == 0 {
            Some(0)
        } else {
            mark_ticks.map(|ticks| units * Amount::from(ticks) * PAISE_PER_TICK)
        };
        // Only sealed accounts are visible. Cash <= 2^126 and inventory value < 2^99.
        Portfolio {
            cash: self.cash,
            units: self.units,
            open_cost,
            realized: self.realized,
            unrealized: value.map(|v| v as i128 - open_cost as i128),
            equity: value.map(|v| self.cash.total() + v),
        }
    }

    pub(crate) fn reserve(&mut self, hold: Assets) -> Check<()> {
        self.cash.reserve(hold.cash, Rejection::InsufficientFunds)?;
        self.units.reserve(hold.units, Rejection::InsufficientInventory)
    }

    pub(crate) fn release(&mut self, hold: Assets) -> Check<()> {
        self.cash.release(hold.cash)?;
        self.units.release(hold.units)
    }

    fn purchase(&mut self, units: Amount, unit_paise: Amount) -> Check<()> {
        self.cash.deliver(units * unit_paise)?;
        self.units.receive(units)?;
        self.costs.push_back(CostLot { units, unit_paise });
        Ok(())
    }

    fn sell(&mut self, units: Amount, unit_paise: Amount) -> Check<()> {
        self.units.deliver(units)?;
        self.cash.receive(units * unit_paise)?;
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
}

#[derive(Clone, Default)]
pub(crate) struct Ledger {
    pub accounts: BTreeMap<Trader, Account>,
    endowments: Assets,
}

impl Ledger {
    pub fn create(&mut self, trader: Trader, cash: Amount, units: u64, basis: u32) -> Check<()> {
        if self.accounts.contains_key(&trader) {
            return Err(Rejection::DuplicateAccount);
        }
        let units = Amount::from(units);
        let mut totals = self.endowments;
        totals.add(Assets { cash, units })?;
        if totals.cash > (1 << 126) || totals.units > Amount::from(u64::MAX) {
            return Err(ArithmeticOverflow);
        }
        let account = Account::open(cash, units, basis)?;
        self.accounts.insert(trader, account);
        self.endowments = totals;
        Ok(())
    }

    pub fn get_mut(&mut self, trader: Trader) -> Check<&mut Account> {
        self.accounts.get_mut(&trader).ok_or(Rejection::UnknownAccount)
    }

    pub fn settle(&mut self, buyer: Trader, seller: Trader, lots: u32, ticks: u32) -> Check<()> {
        if buyer == seller {
            return Err(InconsistentLedger);
        }
        let units = Amount::from(lots);
        let unit_paise = Amount::from(ticks) * PAISE_PER_TICK;
        self.get_mut(buyer)?.purchase(units, unit_paise)?;
        self.get_mut(seller)?.sell(units, unit_paise)
    }

    pub fn reconcile(&self, mut holds: BTreeMap<Trader, Assets>) -> Check<()> {
        let mut totals = Assets::default();
        for (&id, account) in &self.accounts {
            let expected = holds.remove(&id).unwrap_or_default();
            let cash = account.cash.total();
            let units = account.units.total();
            totals.add(Assets { cash, units })?;
            if account.cash.held != expected.cash || account.units.held != expected.units
                || account.costs.iter().map(|lot| lot.units).sum::<Amount>() != units
                || (cash + account.cost()) as i128 - account.opening_value as i128 != account.realized
            {
                return Err(InconsistentLedger);
            }
        }
        if !holds.is_empty() || totals != self.endowments {
            return Err(InconsistentLedger);
        }
        Ok(())
    }
}

impl Ledger {
    pub(crate) fn canonical(&self) -> String {
        use std::fmt::Write;
        let mut out = format!("initial={},{};", self.endowments.cash, self.endowments.units);
        for (id, a) in &self.accounts {
            write!(out, "A,{id},{},{},{},{},{},{};", a.cash.available, a.cash.held,
                   a.units.available, a.units.held, a.realized, a.opening_value).unwrap();
            for lot in &a.costs {
                write!(out, "L,{},{};", lot.units, lot.unit_paise).unwrap();
            }
        }
        out
    }
}
