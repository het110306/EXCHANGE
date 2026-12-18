//! Release-only, in-memory benchmark. No formatting, parsing or journaling in timed calls.
use exchange::{Command, Disposition, Exchange, LimitOrder, Lots, PriceTicks, Report, Side};
use exchange::funded::FundedSession;
use std::hint::black_box;
use std::time::Instant;

fn offer(owner: u64, ticks: u32) -> Command {
    Command::Limit(LimitOrder {
        trader: owner.try_into().unwrap(), side: Side::Sell,
        lots: Lots(1.try_into().unwrap()), limit: PriceTicks(ticks.try_into().unwrap()),
    })
}

fn take(owner: u64) -> Command {
    Command::MarketBuy {
        trader: owner.try_into().unwrap(), lots: Lots(1.try_into().unwrap()),
        budget_paise: 10000.try_into().unwrap(),
    }
}

fn measure(mode: &str, accounts: u64, depth: u32, mut submit: impl FnMut(Command) -> Option<Report>) {
    let cycle = [offer(1, 2000), take(2), offer(2, 2000), take(1)];
    for i in 0..2000 {
        black_box(submit(cycle[i % 4]));
    }
    let n = 100_000;
    let mut times = Vec::with_capacity(n);
    for trial in 1..=5 {
        times.clear();
        let start = Instant::now();
        for i in 0..n {
            let command = cycle[i % 4];
            let t = Instant::now();
            let report = black_box(submit(black_box(command)));
            times.push(t.elapsed().as_nanos());
            if let Some(report) = report {
                assert_eq!(report.trades.len(), i % 2);
                assert_eq!(report.disposition, if i % 2 == 0 { Disposition::Rested(1) }
                           else { Disposition::Filled });
            }
        }
        let elapsed = start.elapsed();
        times.sort_unstable();
        let percentile = |p| times[n * p / 100 - 1];
        println!("{mode},{accounts},{depth},{trial},{n},{:.0},{},{},{},{}",
            n as f64 / elapsed.as_secs_f64(), percentile(50), percentile(95),
            percentile(99), times[n - 1]);
    }
}

fn main() {
    assert!(!cfg!(debug_assertions), "use --release");
    println!("mode,accounts,levels,trial,calls,per_second,p50_ns,p95_ns,p99_ns,max_ns");
    measure("timer", 0, 0, |_| None);
    for depth in [0, 256] {
        let mut book = Exchange::default();
        for level in 0..depth {
            book.process(Ok(offer(1, 2100 + level))).unwrap();
        }
        measure("matching", 0, depth, |cmd| Some(book.process(Ok(cmd)).unwrap()));
        for accounts in [2, 256] {
            let mut s = FundedSession::default();
            for trader in 1..=accounts {
                // One circulating lot. Inactive accounts hold one cost lot each.
                let units = match trader { 1 => u64::from(depth) + 1, 2 => 0, _ => 1 };
                s.create(trader.try_into().unwrap(), 100000, units,
                         if units == 0 { 0 } else { 2000 }).unwrap();
            }
            s.start().unwrap();
            for level in 0..depth {
                s.process(Ok(offer(1, 2100 + level))).unwrap();
            }
            // Warm the FIFO cost layers too, so clone and order trials use the same state.
            for _ in 0..=depth {
                for cmd in [offer(1, 2000), take(2), offer(2, 2000), take(1)] {
                    s.process(Ok(cmd)).unwrap();
                }
            }
            measure("clone_drop", accounts, depth, |_| {
                drop(black_box(s.clone()));
                None
            });
            measure("funded", accounts, depth, |cmd| Some(s.process(Ok(cmd)).unwrap()));
        }
    }
}
