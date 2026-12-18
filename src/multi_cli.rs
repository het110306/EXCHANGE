use std::io::{self, Write};
use exchange::accounts::Trader;
use exchange::multi::{Instrument, MultiSession, Portfolio, N, SYMBOLS};
use exchange::Rejection;
use crate::funded_cli::{show, unsigned};
use crate::{parse, positive, print_book, print_events};

fn create(session: &mut MultiSession, fields: &[&str]) -> Result<(), Rejection> {
    let ["CREATE", trader, cash, positions @ ..] = fields else {
        return Err(Rejection::Syntax);
    };
    if positions.len() % 3 != 0 {
        return Err(Rejection::Syntax);
    }
    let trader = positive(trader)?;
    let cash = unsigned(cash)?;
    let mut opening = [None; N];
    for triple in positions.chunks_exact(3) {
        let index = Instrument::lookup(triple[0])? as usize;
        if opening[index].is_some() {
            return Err(Rejection::Syntax);
        }
        opening[index] = Some((unsigned(triple[1])?, unsigned(triple[2])?));
    }
    session.create(trader, cash, opening.map(Option::unwrap_or_default))
}

fn account(session: &MultiSession, owner: Trader, p: Portfolio, out: &mut impl Write)
    -> io::Result<()>
{
    writeln!(out, "T{owner} cash={} held_cash={} realized={} unrealized={} equity={}",
             p.cash.available, p.cash.held, p.realized, show(p.unrealized), show(p.equity))?;
    for (s, h) in SYMBOLS.into_iter().zip(p.positions) {
        writeln!(out, "{} units={} held_units={} cost={} realized={} mark_ticks={} unrealized={} value={}",
                 s.symbol(), h.units.available, h.units.held, h.open_cost, h.realized,
                 show(session.mark(s)), show(h.unrealized), show(h.value))?;
    }
    Ok(())
}

pub fn handle(session: &mut MultiSession, line: &str, out: &mut impl Write) -> io::Result<()> {
    let fields: Vec<_> = line.split_whitespace().collect();
    let control = match fields.as_slice() {
        ["CREATE", ..] => create(session, &fields).map(|_| "Created"),
        ["START"] => session.start().map(|_| "Started"),
        ["INSTRUMENTS"] => {
            for s in SYMBOLS {
                writeln!(out, "{} synthetic tick_paise={} units_per_lot=1 currency=SIM_INR",
                         s.symbol(), s.tick())?;
            }
            return Ok(());
        }
        ["ACCOUNT", id] => match positive::<Trader>(id).and_then(|t| Ok((t, session.portfolio(t)?))) {
            Ok((trader, p)) => return account(session, trader, p, out),
            Err(reason) => Err(reason),
        },
        ["PORTFOLIO"] => {
            for trader in session.traders() {
                account(session, trader, session.portfolio(trader).expect("registered trader"), out)?;
            }
            return writeln!(out, "EndPortfolio");
        }
        ["BOOK" | "HISTORY", name] => match Instrument::lookup(name) {
            Ok(s) if fields[0] == "BOOK" => return print_book(out, session.book(s)),
            Ok(s) => {
                for t in session.history(s) {
                    writeln!(out, "{} maker={} taker={} lots={} ticks={}",
                             s.symbol(), t.maker, t.taker, t.lots, t.ticks)?;
                }
                return writeln!(out, "EndHistory");
            }
            Err(reason) => Err(reason),
        },
        ["ACCOUNT" | "PORTFOLIO" | "BOOK" | "HISTORY" | "INSTRUMENTS" | "START", ..] => {
            Err(Rejection::Syntax)
        }
        _ => {
            let symbol = fields.get(1).ok_or(Rejection::Syntax).and_then(|s| Instrument::lookup(s));
            let input = symbol.and_then(|s| {
                let order = format!("{} {}", fields[0], fields[2..].join(" "));
                parse(&order).map(|cmd| (s, cmd))
            });
            let report = session.process(input).map_err(|_| io::Error::other("SequenceExhausted"))?;
            print_events(out, report, symbol.map_or("?", Instrument::symbol))?;
            if let Ok(s) = symbol {
                print_book(out, session.book(s))?;
            }
            return Ok(());
        }
    };
    match control {
        Ok(result) => writeln!(out, "{result}"),
        Err(error) => writeln!(out, "Rejected({error:?})"),
    }
}
