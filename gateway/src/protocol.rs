//! Wire validation and deterministic response projections. No locks or network I/O.
use exchange::accounts::Trader;
use exchange::multi::{Instrument, MultiSession, SYMBOLS};
use exchange::{Command, Disposition, LimitOrder, Lots, PriceTicks, Report, Side};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::str::FromStr;

use crate::venue::Depth;

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Order {
    Limit { request_id: String, symbol: String, side: String, lots: String, ticks: String },
    MarketBuy { request_id: String, symbol: String, lots: String, budget_paise: String },
    MarketSell { request_id: String, symbol: String, lots: String },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Cancel {
    request_id: String,
    symbol: String,
    order_id: String,
}

#[derive(Deserialize, Serialize)]
pub enum Intent {
    Order(Order),
    Cancel(Cancel),
}

type Check<T> = Result<T, &'static str>;

fn positive<T: FromStr>(s: &str) -> Check<T> {
    if s.is_empty() || s.starts_with('0') || !s.bytes().all(|v| v.is_ascii_digit()) {
        return Err("InvalidInteger");
    }
    s.parse().map_err(|_| "OutOfRange")
}

impl Intent {
    pub fn validate(&self, trader: Trader) -> Check<(String, Instrument, Command)> {
        use Order::*;
        let (id, symbol, command) = match self {
            Self::Order(Limit { request_id, symbol, side, lots, ticks }) => {
                let side = match side.as_str() {
                    "buy" => Side::Buy,
                    "sell" => Side::Sell,
                    _ => return Err("InvalidSide"),
                };
                (request_id, symbol, Command::Limit(LimitOrder {
                    trader, side, lots: Lots(positive(lots)?), limit: PriceTicks(positive(ticks)?),
                }))
            }
            Self::Order(MarketBuy { request_id, symbol, lots, budget_paise }) =>
                (request_id, symbol, Command::MarketBuy {
                    trader, lots: Lots(positive(lots)?), budget_paise: positive(budget_paise)?,
                }),
            Self::Order(MarketSell { request_id, symbol, lots }) =>
                (request_id, symbol, Command::MarketSell { trader, lots: Lots(positive(lots)?) }),
            Self::Cancel(Cancel { request_id, symbol, order_id }) =>
                (request_id, symbol, Command::Cancel { trader, target: positive(order_id)? }),
        };
        if !(1..=64).contains(&id.len())
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
            return Err("InvalidRequestId");
        }
        Ok((id.clone(), Instrument::lookup(symbol).map_err(|_| "UnknownInstrument")?, command))
    }
}

pub fn trade(maker: u64, taker: u64, lots: u32, ticks: u32) -> Value {
    json!({"maker":maker.to_string(), "taker":taker.to_string(),
           "lots":lots.to_string(), "ticks":ticks.to_string()})
}

pub fn receipt(report: &Report, symbol: Instrument, id: &str) -> Value {
    use Disposition::*;
    let trades: Vec<_> = report.trades.iter()
        .map(|t| trade(t.maker, t.taker, t.lots, t.price.0.get())).collect();
    let mut out = json!({"sequence":report.sequence.to_string(), "request_id":id,
                         "symbol":symbol.symbol(), "trades":trades});
    let (status, lots) = match &report.disposition {
        Filled => ("filled", 0),
        Rested(q) => ("rested", *q),
        ExpiredSelfTrade(q) => ("expired_self_trade", *q),
        ExpiredBudget(q) => ("expired_budget", *q),
        ExpiredNoLiquidity(q) => ("expired_no_liquidity", *q),
        Cancelled { target, lots } => {
            out["order_id"] = json!(target.to_string());
            ("cancelled", *lots)
        }
        Rejected(reason) => {
            out["error"] = json!({"code":format!("{reason:?}")});
            ("rejected", 0)
        }
    };
    out["status"] = json!(status);
    out["unfilled_lots"] = json!(lots.to_string());
    out
}

fn optional(v: Option<impl ToString>) -> Option<String> {
    v.map(|n| n.to_string())
}

pub fn account(engine: &MultiSession, owner: Trader) -> Value {
    let cash = engine.portfolio(owner).unwrap().cash;
    let mut orders = Vec::new();
    for symbol in SYMBOLS {
        let b = engine.book(symbol);
        for (side, levels) in [("buy", b.bids()), ("sell", b.asks())] {
            for (price, queue) in levels {
                for order in queue.iter().filter(|o| o.trader == owner) {
                    orders.push(json!({"order_id":order.id.to_string(), "symbol":symbol.symbol(),
                                       "side":side, "ticks":price.0.to_string(),
                                       "lots":order.remaining.to_string()}));
                }
            }
        }
    }
    json!({"trader":owner.to_string(), "available_paise":cash.available.to_string(),
           "held_paise":cash.held.to_string(), "orders":orders})
}

pub fn portfolio(engine: &MultiSession, owner: Trader) -> Value {
    let p = engine.portfolio(owner).unwrap();
    let positions = SYMBOLS.map(|s| {
        let h = &p.positions[s as usize];
        json!({"symbol":s.symbol(), "available_lots":h.units.available.to_string(),
               "held_lots":h.units.held.to_string(), "mark_ticks":optional(engine.mark(s)),
               "cost_paise":h.open_cost.to_string(), "value_paise":optional(h.value),
               "realized_paise":h.realized.to_string(), "unrealized_paise":optional(h.unrealized)})
    });
    json!({"positions":positions, "equity_paise":optional(p.equity),
           "realized_paise":p.realized.to_string(), "unrealized_paise":optional(p.unrealized)})
}

fn stats(engine: &MultiSession, s: Instrument, depth: &Depth) -> Value {
    let history = engine.history(s);
    let bid = depth.bids.keys().next_back().copied();
    let ask = depth.asks.keys().next().copied();
    let volume: u128 = history.iter().map(|t| u128::from(t.lots)).sum();
    json!({"best_bid_ticks":optional(bid), "best_ask_ticks":optional(ask),
           "spread_ticks":optional(ask.zip(bid).map(|(a,b)| a-b)),
           "last_ticks":optional(engine.mark(s)), "trade_count":history.len().to_string(),
           "volume_lots":volume.to_string()})
}

pub fn book(engine: &MultiSession, s: Instrument) -> Value {
    let depth = Depth::read(engine, s);
    let level = |(&p, &q): (&u32, &u128)| json!({"ticks":p.to_string(), "lots":q.to_string()});
    json!({"symbol":s.symbol(), "stats":stats(engine, s, &depth),
           "bids":depth.bids.iter().rev().map(level).collect::<Vec<_>>(),
           "asks":depth.asks.iter().map(level).collect::<Vec<_>>()})
}

pub fn snapshot(engine: &MultiSession, owner: Trader) -> Value {
    json!({"type":"snapshot", "sequence":engine.sequence().to_string(),
           "books":SYMBOLS.map(|s| book(engine, s)), "account":account(engine, owner),
           "portfolio":portfolio(engine, owner)})
}

pub fn market(engine: &MultiSession, s: Instrument, old: Depth, ack: &Value) -> Value {
    if ack.get("error").is_some() {
        return Value::Null;
    }
    let depth = Depth::read(engine, s);
    let changes: Vec<_> = depth.changes(&old).into_iter().map(|(side, ticks, lots)| {
        json!({"side":side, "ticks":ticks.to_string(), "lots":lots.to_string()})
    }).collect();
    json!({"symbol":s.symbol(), "stats":stats(engine, s, &depth),
           "changes":changes, "trades":ack["trades"]})
}
