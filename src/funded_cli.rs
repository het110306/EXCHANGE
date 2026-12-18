//! Setup and queries are outside the trading sequence.
use std::io::{self, Write};

use exchange::accounts::{Account, Trader};
use exchange::funded::FundedSession;
use exchange::Rejection;

use crate::{parse, positive, print_report};

pub(crate) fn unsigned<T: std::str::FromStr>(field: &str) -> Result<T, Rejection> {
    if !field.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Rejection::InvalidInteger);
    }
    field.parse().map_err(|_| Rejection::OutOfRange)
}

fn create(session: &mut FundedSession, fields: &[&str]) -> Result<(), Rejection> {
    let ["CREATE", id, cash, units, basis] = fields else {
        return Err(Rejection::Syntax);
    };
    session.create(positive(id)?, unsigned(cash)?, unsigned(units)?, unsigned(basis)?)
}

pub(crate) fn show(value: Option<impl ToString>) -> String {
    value.map_or_else(|| "NA".to_string(), |v| v.to_string())
}

fn account(out: &mut impl Write, id: Trader, account: &Account, mark: Option<u32>)
    -> io::Result<()>
{
    let p = account.portfolio(mark);
    writeln!(out,
        "T{id} cash={} held_cash={} units={} held_units={} cost={} realized={} mark_ticks={} unrealized={} equity={}",
        p.cash.available, p.cash.held, p.units.available, p.units.held, p.open_cost,
        p.realized, show(mark), show(p.unrealized), show(p.equity))
}

pub fn handle(session: &mut FundedSession, line: &str, out: &mut impl Write) -> io::Result<()> {
    let fields: Vec<_> = line.split_whitespace().collect();
    let control = match fields.as_slice() {
        ["CREATE", ..] => create(session, &fields).map(|_| "Created"),
        ["START"] => session.start().map(|_| "Started"),
        ["ACCOUNT", id] => match positive::<Trader>(id) {
            Ok(id) => match session.accounts().get(&id) {
                Some(a) => return account(out, id, a, session.mark_ticks()),
                None => Err(Rejection::UnknownAccount),
            },
            Err(e) => Err(e),
        },
        ["PORTFOLIO"] => {
            for (&id, a) in session.accounts() {
                account(out, id, a, session.mark_ticks())?;
            }
            return writeln!(out, "EndPortfolio");
        }
        ["PORTFOLIO" | "ACCOUNT" | "START", ..] => Err(Rejection::Syntax),
        _ => {
            let report = session.process(parse(line))
                .map_err(|_| io::Error::other("SequenceExhausted"))?;
            return print_report(out, report, session.book());
        }
    };
    match control {
        Ok(result) => writeln!(out, "{result}"),
        Err(error) => writeln!(out, "Rejected({error:?})"),
    }
}
