use exchange::accounts::{Balance, Portfolio, Trader};
use exchange::funded::FundedSession;
use exchange::{Command, Disposition::*, LimitOrder, Lots, PriceTicks, Rejection::*, Side::*};

fn id(n: u64) -> Trader {
    n.try_into().unwrap()
}

fn limit(owner: u64, side: exchange::Side, qty: u32, price: u32) -> Command {
    Command::Limit(LimitOrder {
        trader: id(owner),
        side,
        lots: Lots(qty.try_into().unwrap()),
        limit: PriceTicks(price.try_into().unwrap()),
    })
}

fn buy(owner: u64, qty: u32, budget: u128) -> Command {
    Command::MarketBuy {
        trader: id(owner),
        lots: Lots(qty.try_into().unwrap()),
        budget_paise: budget.try_into().unwrap(),
    }
}

fn sell(owner: u64, qty: u32) -> Command {
    Command::MarketSell { trader: id(owner), lots: Lots(qty.try_into().unwrap()) }
}

fn cancel(owner: u64, target: u64) -> Command {
    Command::Cancel { trader: id(owner), target: id(target) }
}

fn session(openings: &[(u128, u64, u32)]) -> FundedSession {
    let mut s = FundedSession::default();
    for (i, &(cash, units, basis)) in openings.iter().enumerate() {
        s.create(id(i as u64 + 1), cash, units, basis).unwrap();
    }
    s.start().unwrap();
    s
}

fn view(s: &FundedSession, owner: u64) -> Portfolio {
    s.accounts()[&id(owner)].portfolio(s.mark_ticks())
}

fn expect(s: &mut FundedSession, cmd: Command, expected: exchange::Disposition) {
    let before = s.clone();
    let result = s.process(Ok(cmd)).unwrap();
    assert_eq!(result.disposition, expected);
    if matches!(expected, Rejected(_)) {
        assert!(result.trades.is_empty());
        assert_eq!(before.accounts(), s.accounts());
        assert_eq!(before.mark_ticks(), s.mark_ticks());
        assert_eq!(before.book().bids(), s.book().bids());
        assert_eq!(before.book().asks(), s.book().asks());
    }
}

#[test]
fn initialization_and_conservation_have_separate_boundaries() {
    let mut s = FundedSession::default();
    assert_eq!(s.create(id(1), 5, 1, 0), Err(InvalidBasis));
    assert_eq!(s.create(id(1), 5, 0, 1), Err(InvalidBasis));
    s.create(id(1), 10, 0, 0).unwrap();
    assert_eq!(s.create(id(1), 50, 0, 0), Err(DuplicateAccount));
    expect(&mut s, buy(1, 1, 1), Rejected(NotStarted));
    s.start().unwrap();
    assert_eq!(s.start(), Err(AlreadyStarted));
    assert_eq!(s.create(id(2), 25, 1, 2), Err(AlreadyStarted));
    expect(&mut s, limit(2, Buy, 1, 1), Rejected(UnknownAccount));
    assert_eq!(s.accounts().len(), 1);
    assert_eq!(view(&s, 1).equity, Some(10));
}

#[test]
fn cash_holds_prevent_double_spending_and_cancel_releases_exactly_one() {
    let mut s = session(&[(10000, 0, 0)]);
    expect(&mut s, limit(1, Buy, 2, 1000), Rested(2));
    expect(&mut s, limit(1, Buy, 1, 1), Rejected(InsufficientFunds));
    expect(&mut s, limit(1, Sell, 1, 1), Rejected(InsufficientInventory));
    expect(&mut s, buy(1, 1, 1), Rejected(InsufficientFunds));
    assert_eq!(view(&s, 1).cash, Balance { available: 0, held: 10000 });
    expect(&mut s, cancel(1, 1), Cancelled { target: 1, lots: 2 });
    assert_eq!(view(&s, 1).cash, Balance { available: 10000, held: 0 });
}

#[test]
fn improvement_refund_and_cancellation_of_partially_filled_buy() {
    let mut s = session(&[(20000, 0, 0), (0, 1, 1800)]);
    expect(&mut s, limit(2, Sell, 1, 1900), Rested(1));
    assert_eq!(view(&s, 2).unrealized, None);
    expect(&mut s, limit(1, Buy, 2, 2000), Rested(1));
    assert_eq!(view(&s, 1).cash, Balance { available: 500, held: 10000 });
    assert_eq!(view(&s, 1).units.available, 1);
    assert_eq!(view(&s, 2).cash.available, 9500);
    assert_eq!(view(&s, 2).realized, 500);
    expect(&mut s, cancel(2, 2), Rejected(NotOwner));
    expect(&mut s, cancel(1, 2), Cancelled { target: 2, lots: 1 });
    assert_eq!(view(&s, 1).cash.available, 10500);
    expect(&mut s, cancel(1, 2), Rejected(UnknownOrder));
}

#[test]
fn held_stock_is_unavailable_and_a_buy_must_fund_the_full_budget() {
    let mut s = session(&[(995, 0, 0), (0, 5, 101)]);
    expect(&mut s, limit(2, Sell, 4, 100), Rested(4));
    expect(&mut s, sell(2, 2), Rejected(InsufficientInventory));
    expect(&mut s, buy(1, 2, 1000), Rejected(InsufficientFunds));
    expect(&mut s, limit(1, Buy, 1, 200), Rejected(InsufficientFunds));
    expect(&mut s, buy(1, 2, 995), ExpiredBudget(1));
    assert_eq!(view(&s, 1).cash, Balance { available: 495, held: 0 });
    assert_eq!(view(&s, 2).units, Balance { available: 1, held: 3 });
    expect(&mut s, cancel(2, 1), Cancelled { target: 1, lots: 3 });
    assert_eq!(view(&s, 2).units, Balance { available: 4, held: 0 });
}

#[test]
fn self_cross_commits_earlier_trades_and_keeps_only_maker_holds() {
    let mut s = session(&[(2000, 3, 100), (0, 1, 110)]);
    expect(&mut s, limit(2, Sell, 1, 100), Rested(1));
    expect(&mut s, limit(1, Sell, 2, 101), Rested(2));
    expect(&mut s, buy(1, 3, 2000), ExpiredSelfTrade(2));
    assert_eq!(view(&s, 1).cash, Balance { available: 1500, held: 0 });
    assert_eq!(view(&s, 1).units, Balance { available: 2, held: 2 });
    expect(&mut s, limit(1, Buy, 2, 101), ExpiredSelfTrade(2));
    assert_eq!(view(&s, 1).cash.held, 0);
    expect(&mut s, limit(1, Buy, 1, 99), Rested(1));
    expect(&mut s, sell(1, 2), ExpiredSelfTrade(2));
    assert_eq!(view(&s, 1).cash.held, 495);
    assert_eq!(view(&s, 1).units.held, 2);
}

#[test]
fn fifo_disposal_crosses_cost_lots_and_marks_remaining_units() {
    let mut s = session(&[(1000, 1, 80), (0, 2, 110), (2000, 0, 0)]);
    expect(&mut s, limit(2, Sell, 2, 100), Rested(2));
    expect(&mut s, buy(1, 4, 1000), ExpiredNoLiquidity(2));
    assert_eq!(view(&s, 2).realized, -100);
    expect(&mut s, limit(3, Buy, 2, 95), Rested(2));
    expect(&mut s, sell(1, 3), ExpiredNoLiquidity(1));
    let p = view(&s, 1);
    assert_eq!(p.open_cost, 500);
    assert_eq!(p.realized, 50); // 950 proceeds - (400 + 500) FIFO cost
    assert_eq!(p.unrealized, Some(-25));
    assert_eq!(p.equity, Some(1425));
    assert_eq!(p.units, Balance { available: 1, held: 0 });
    assert_eq!(view(&s, 3).cash, Balance { available: 1050, held: 0 });
}

#[test]
fn maximum_notional_and_aggregate_overflow() {
    let mut s = FundedSession::default();
    s.create(id(1), 1 << 126, 0, 0).unwrap();
    assert_eq!(s.create(id(2), u128::MAX, 0, 0), Err(ArithmeticOverflow));
    assert_eq!(s.create(id(2), 1, 0, 0), Err(ArithmeticOverflow));
    s.create(id(2), 0, u64::MAX, 1).unwrap();
    assert_eq!(s.create(id(3), 0, 1, 1), Err(ArithmeticOverflow));
    s.start().unwrap();
    let max = u32::MAX;
    let cost = 5 * u128::from(max).pow(2);
    expect(&mut s, limit(2, Sell, max, max), Rested(max));
    expect(&mut s, buy(1, max, u128::MAX), Rejected(InsufficientFunds));
    expect(&mut s, buy(1, max, cost), Filled);
    assert_eq!(view(&s, 1).cash.available, (1 << 126) - cost);
    assert_eq!(view(&s, 2).cash.available, cost);
    assert_eq!(view(&s, 2).units.available, u128::from(u64::MAX - u64::from(max)));
}
