mod multi_cli;
use exchange::multi::MultiSession;
use exchange::journal::{Journal, Recorded};
use exchange::funded::FundedSession;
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
    print_events(out, report, "SIM")?;
    print_book(out, book)
}

fn print_events(out: &mut impl Write, report: Report, symbol: &str) -> io::Result<()> {
    writeln!(out, "{symbol} #{}", report.sequence)?;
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
    Ok(())
}

fn print_book(out: &mut impl Write, book: &Exchange) -> io::Result<()> {
    print_levels(out, "BIDS", book.bids(), Side::Buy)?;
    print_levels(out, "ASKS", book.asks(), Side::Sell)
}

enum Session {
    Matching(Exchange),
    Funded(FundedSession),
    Multi(MultiSession),
}

impl Recorded for Session {
    fn new(mode: &str) -> io::Result<Self> {
        match mode {
            "matching" => Ok(Self::Matching(Exchange::default())),
            "multi" => Ok(Self::Multi(MultiSession::default())),
            "funded" => Ok(Self::Funded(FundedSession::default())),
            _ => Err(io::Error::other("unknown session mode")),
        }
    }

    fn mode(&self) -> &'static str {
        match self {
            Self::Matching(_) => "matching",
            Self::Multi(_) => "multi",
            Self::Funded(_) => "funded",
        }
    }

    fn canonical(&self) -> String {
        match self {
            Self::Matching(book) => book.canonical(),
            Self::Multi(session) => session.canonical(),
            Self::Funded(session) => session.canonical(),
        }
    }

    fn handle(&mut self, line: &str, out: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Matching(book) => {
                let report = book.process(parse(line))
                    .map_err(|_| io::Error::other("SequenceExhausted"))?;
                print_report(out, report, book)
            }
            Self::Multi(session) => multi_cli::handle(session, line, out),
            Self::Funded(session) => funded_cli::handle(session, line, out),
        }
    }
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let (mut session, mut log) = match args.as_slice() {
        [flag, path] if flag == "--replay" || flag == "--resume" => {
            let resume = flag == "--resume";
            let (session, journal) = Journal::open::<Session>(path.as_ref(), resume, &mut out)?;
            if !resume {
                out.flush()?;
                journal.summary(&session);
                return Ok(());
            }
            (session, Some(journal))
        }
        _ => {
            let (mode, rest) = match args.as_slice() {
                [flag, rest @ ..] if flag == "--funded" => ("funded", rest),
                [flag, rest @ ..] if flag == "--multi" => ("multi", rest),
                rest => ("matching", rest),
            };
            let session = Session::new(mode)?;
            let log = match rest {
                [] => None,
                [flag, path] if flag == "--record" => Some(Journal::create(path.as_ref(), &session)?),
                _ => return Err(io::Error::other(
                    "usage: exchange [--funded|--multi] [--record FILE] | --replay FILE | --resume FILE")),
            };
            (session, log)
        }
    };
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(journal) = &mut log {
            let mut events = Vec::new();
            session.handle(&line, &mut events)?;
            // An append error terminates this writer before exposing tentative events.
            journal.append(&line, &events, &session)?;
            out.write_all(&events)?;
        } else {
            session.handle(&line, &mut out)?;
        }
        out.flush()?;
    }
    if let Some(journal) = log {
        journal.summary(&session);
    }
    Ok(())
}
