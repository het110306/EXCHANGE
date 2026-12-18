mod funded_cli;

use std::io::{self, BufRead, Write};
use std::str::FromStr;

use exchange::{Command, Disposition, Exchange, Levels, LimitOrder, Lots, PriceTicks, Rejection, Report, Side};

fn positive<T: FromStr>(field: &str) -> Result<T, Rejection> {
    if !field.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Rejection::InvalidInteger);
    }
    let digits = field.trim_start_matches('0');
    if digits.is_empty() {
        return Err(Rejection::ZeroValue);
    }
    digits.parse().map_err(|_| Rejection::OutOfRange)
}

fn parse(line: &str) -> Result<Command, Rejection> {
    let fields: Vec<_> = line.split_whitespace().collect();
    if let ["CANCEL", trader, target] = fields.as_slice() {
        return Ok(Command::Cancel { trader: positive(trader)?, target: positive(target)? });
    }
    if let ["MARKET", trader, "BUY", lots, budget] = fields.as_slice() {
        return Ok(Command::MarketBuy {
            trader: positive(trader)?,
            lots: Lots(positive(lots)?),
            budget_paise: positive(budget)?,
        });
    }
    if let ["MARKET", trader, "SELL", lots] = fields.as_slice() {
        return Ok(Command::MarketSell {
            trader: positive(trader)?,
            lots: Lots(positive(lots)?),
        });
    }
    let ["LIMIT", trader, side, lots, ticks] = fields.as_slice() else {
        return Err(Rejection::Syntax);
    };
    let trader = positive(trader)?;
    let side = match *side {
        "BUY" => Side::Buy,
        "SELL" => Side::Sell,
        _ => return Err(Rejection::Syntax),
    };
    Ok(Command::Limit(LimitOrder {
        trader,
        side,
        lots: Lots(positive(lots)?),
        limit: PriceTicks(positive(ticks)?),
    }))
}

fn print_levels(
    out: &mut impl Write,
    label: &str,
    levels: &Levels,
    side: Side,
) -> io::Result<()> {
    write!(out, "{label}")?;
    if levels.is_empty() {
        write!(out, " -")?;
    }
    let mut entries = levels.iter();
    while let Some((price, queue)) = match side {
        Side::Buy => entries.next_back(),
        Side::Sell => entries.next(),
    } {
        write!(out, " {}[", price.0)?;
        for (index, order) in queue.iter().enumerate() {
            if index > 0 {
                write!(out, ",")?;
            }
            write!(out, "#{}:T{}x{}", order.id, order.trader, order.remaining)?;
        }
        write!(out, "]")?;
    }
    writeln!(out)
}

fn print_report(out: &mut impl Write, report: Report, book: &Exchange) -> io::Result<()> {
    writeln!(out, "SIM #{}", report.sequence)?;
    for trade in report.trades {
        writeln!(
            out, "TRADE maker={} taker={} lots={} ticks={}",
            trade.maker, trade.taker, trade.lots, trade.price.0
        )?;
    }
    match report.disposition {
        Disposition::Cancelled { target, lots } => writeln!(out, "Cancelled({target}, {lots})")?,
        Disposition::Filled => writeln!(out, "Filled")?,
        Disposition::Rested(lots) => writeln!(out, "Rested({lots})")?,
        Disposition::ExpiredSelfTrade(lots) => writeln!(out, "Expired({lots}, SelfTrade)")?,
        Disposition::ExpiredNoLiquidity(lots) => writeln!(out, "Expired({lots}, NoLiquidity)")?,
        Disposition::ExpiredBudget(lots) => writeln!(out, "Expired({lots}, Budget)")?,
        Disposition::Rejected(reason) => writeln!(out, "Rejected({reason:?})")?,
    }
    print_levels(out, "BIDS", book.bids(), Side::Buy)?;
    print_levels(out, "ASKS", book.asks(), Side::Sell)
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut funded = match args.as_slice() {
        [] => None,
        [flag] if flag == "--funded" => Some(exchange::funded::FundedSession::default()),
        _ => return Err(io::Error::other("usage: exchange [--funded]")),
    };
    let mut book = Exchange::default();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(session) = &mut funded {
            funded_cli::handle(session, &line, &mut out)?;
        } else {
            let report = book.process(parse(&line))
                .map_err(|_| io::Error::other("SequenceExhausted"))?;
            print_report(&mut out, report, &book)?;
        }
        out.flush()?;
    }
    Ok(())
}
