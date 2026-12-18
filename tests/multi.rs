use exchange::multi::{Instrument, Instrument::*, MultiSession};
use exchange::{Command, Disposition, Disposition::*, LimitOrder, Lots, PriceTicks, Rejection::*, Side, Side::*};
use std::num::NonZeroU64;

fn id(n: u64) -> NonZeroU64 {
    n.try_into().unwrap()
}

fn limit(owner: u64, side: Side, units: u32, price: u32) -> Command {
    Command::Limit(LimitOrder {
        trader: id(owner), side, lots: Lots(units.try_into().unwrap()),
        limit: PriceTicks(price.try_into().unwrap()),
    })
}

fn run(session: &mut MultiSession, instrument: Instrument, cmd: Command, expected: Disposition) {
    let before = session.canonical();
    let report = session.process(Ok((instrument, cmd))).unwrap();
    assert_eq!(report.disposition, expected);
    if matches!(expected, Rejected(_)) {
        assert!(report.trades.is_empty());
        let after = session.canonical();
        // Only the outer sequence advances. All book, position and history bytes must match.
        assert_eq!(before.splitn(3, ';').last(), after.splitn(3, ';').last());
    }
}

fn setup() -> MultiSession {
    let mut session = MultiSession::default();
    session.create(id(1), 10000, [(0, 0); 3]).unwrap();
    session.create(id(2), 0, [(2, 900), (1, 400), (0, 0)]).unwrap();
    session.start().unwrap();
    session
}

#[test]
fn overlapping_bids_cannot_spend_the_same_cash_twice() {
    let mut s = setup();
    run(&mut s, Alpha, limit(1, Buy, 1, 1200), Rested(1));
    run(&mut s, Beta, limit(1, Buy, 1, 500), Rejected(InsufficientFunds));
    run(&mut s, Beta, limit(1, Buy, 1, 400), Rested(1));
    assert_eq!(s.portfolio(id(1)).unwrap().cash.held, 10000);
    let cancel = Command::Cancel { trader: id(1), target: id(1) };
    run(&mut s, Beta, cancel, Rejected(UnknownOrder));
    run(&mut s, Alpha, cancel, Cancelled { target: 1, lots: 1 });
    let p = s.portfolio(id(1)).unwrap();
    assert_eq!((p.cash.available, p.cash.held), (6000, 4000));
    run(&mut s, Gamma, limit(1, Buy, 1, 6000), Rested(1));
}

#[test]
fn same_tick_numbers_never_cross_books_or_move_foreign_inventory() {
    let mut s = setup();
    run(&mut s, Alpha, limit(1, Buy, 1, 500), Rested(1));
    run(&mut s, Beta, limit(2, Sell, 1, 500), Rested(1));
    run(&mut s, Beta, limit(2, Sell, 1, 500), Rejected(InsufficientInventory));
    run(&mut s, Gamma, limit(2, Sell, 1, 500), Rejected(InsufficientInventory));
    assert_eq!(s.portfolio(id(2)).unwrap().positions[0].units.available, 2);
    assert_eq!(s.mark(Beta), None);
    assert_eq!(s.mark(Alpha), None);
    run(&mut s, Alpha, limit(2, Sell, 1, 500), Filled);
    assert_eq!(s.mark(Alpha), Some(500));
    assert_eq!(s.portfolio(id(2)).unwrap().equity, None);
    let buy = |budget: u128| Command::MarketBuy {
        trader: id(1), lots: Lots(1.try_into().unwrap()), budget_paise: budget.try_into().unwrap(),
    };
    run(&mut s, Beta, buy(4999), ExpiredBudget(1));
    run(&mut s, Beta, buy(5000), Filled);
    assert_eq!(s.history(Alpha)[0].taker, 5);
    assert_eq!(s.history(Beta)[0].taker, 7);
    assert!(s.history(Gamma).is_empty());
    let p = s.portfolio(id(2)).unwrap();
    assert_eq!(p.cash.available, 7500);
    assert_eq!(p.realized, -1000);
    assert_eq!(p.unrealized, Some(-2000));
    assert_eq!(p.equity, Some(10000));
    assert_eq!(s.portfolio(id(1)).unwrap().equity, Some(10000));
}

#[test]
fn self_cross_refunds_only_one_symbol_and_proceeds_fund_another() {
    let mut s = setup();
    run(&mut s, Beta, limit(1, Buy, 1, 400), Rested(1));
    run(&mut s, Alpha, limit(1, Buy, 1, 1000), Rested(1));
    run(&mut s, Alpha, limit(2, Sell, 1, 900), Filled);
    run(&mut s, Alpha, limit(1, Sell, 1, 1000), Rested(1));
    run(&mut s, Alpha, limit(1, Buy, 1, 200), Rested(1));
    run(&mut s, Alpha, limit(1, Sell, 1, 200), Rejected(InsufficientInventory));
    run(&mut s, Beta, limit(2, Sell, 1, 400), Filled);
    run(&mut s, Beta, limit(1, Sell, 1, 300), Rested(1));
    run(&mut s, Beta, limit(1, Buy, 1, 300), Rejected(InsufficientFunds));
    run(&mut s, Alpha, Command::Cancel { trader: id(1), target: id(5) },
        Cancelled { target: 5, lots: 1 });
    run(&mut s, Beta, limit(1, Buy, 1, 100), Rested(1));
    run(&mut s, Gamma, limit(2, Buy, 1, 9000), Rested(1));
    assert_eq!(s.portfolio(id(2)).unwrap().cash.held, 9000);
    run(&mut s, Beta, Command::Cancel { trader: id(1), target: id(11) },
        Cancelled { target: 11, lots: 1 });
    run(&mut s, Beta, limit(1, Buy, 1, 50), Rested(1));
    let market = Command::MarketBuy {
        trader: id(1), lots: Lots(1.try_into().unwrap()), budget_paise: 500.try_into().unwrap(),
    };
    run(&mut s, Alpha, market, ExpiredSelfTrade(1));
    let p = s.portfolio(id(1)).unwrap();
    assert_eq!((p.cash.available, p.cash.held), (500, 500));
    assert_eq!(p.positions[0].units.held, 1);
    assert_eq!(p.positions[1].units.held, 1);
}

#[test]
fn maximum_inventory_is_per_instrument_and_opening_is_atomic() {
    let mut s = MultiSession::default();
    s.create(id(1), 0, [(u64::MAX, u32::MAX); 3]).unwrap();
    assert_eq!(s.create(id(2), 5, [(0, 0), (0, 0), (1, 1)]), Err(ArithmeticOverflow));
    s.create(id(2), 1 << 126, [(0, 0); 3]).unwrap();
    assert_eq!(s.traders().count(), 2);
}
