# Phase 3 single-instrument baseline · 19 December 2026

Local measurements on the development Mac, Apple M5 (10 CPU cores), 16 GiB, arm64 macOS 27.2.1 build 26B131. AC connected, charging when checked. Native Rust 1.100.1, LLVM 23.1.5, Cargo release with overflow checks on. Python 3.9.6 for the CLI driver. Base revision c3bb42c plus the Phase 3 changes in this commit. No CPU pinning or background-process isolation. These results precede the multi-instrument changes.

From the repository root, build and run individually. Redirect the CSV streams to new files to keep the original [core](core.csv) and [CLI](cli.csv) results.

```sh
source "$HOME/.cargo/env"
cargo run --locked --offline --release --example bench
cargo build --locked --offline --release
python3 benchmarks/cli.py
```

## In-memory orders

Each row is the median of five trials, by metric. Each trial times 100,000 individual order submissions after a 2,000-order warm-up per configuration. Each four-order cycle posts one sell at 2000 ticks, fills it with a budgeted buy, then reverses the roles. All commands succeed. Trades per second equal half the order rate. Background asks are one lot each at different levels starting at 2100. Active depth alternates between the listed level count and one extra level. Only two traders are active. Idle accounts carry one cost lot. The circulating unit and background stock are warmed through FIFO before measuring clones.

| Mode | Accounts | Background levels | Orders/s | P50 ns | P95 ns | P99 ns |
|---|---:|---:|---:|---:|---:|---:|
| Matching | — | 0 | 17,955,472 | 42 | 42 | 42 |
| Matching | — | 256 | 18,142,920 | 42 | 42 | 83 |
| Funded | 2 | 0 | 5,769,078 | 166 | 167 | 208 |
| Funded | 256 | 0 | 169,359 | 5,834 | 6,042 | 6,292 |
| Funded | 2 | 256 | 164,237 | 6,041 | 6,250 | 6,541 |
| Funded | 256 | 256 | 83,532 | 11,875 | 12,208 | 13,708 |

Rust Instant measures submit through return, including the internal staged transaction, excluding report destruction, checks and sorting. Throughput is count divided by elapsed loop time, including per-call timers, validation and report disposal. Percentiles use nearest rank. The empty timer control measured 0/42/42 ns at P50/95/99. Matching-only times are at the clock resolution limit. The small throughput difference between matching rows is within trial variation. These are serial hot-path tests, with no waiting queue, parsing, storage or display. They cannot establish saturation latency or realistic mixed-flow capacity.

## Isolated full-state copy and destruction

Same harness and timing, cloning the baseline funded session and dropping the black-boxed copy without matching. Each row reports nanoseconds per clone plus drop.

| Accounts | Levels | P50 | P95 | P99 |
|---:|---:|---:|---:|---:|
| 2 | 0 | 42 | 84 | 84 |
| 256 | 0 | 4,166 | 4,334 | 4,542 |
| 2 | 256 | 4,084 | 4,250 | 4,375 |
| 256 | 256 | 8,417 | 8,750 | 9,542 |

At 256 accounts and 256 resting levels the isolated median is about 71% of the 11,875 ns funded median. This ratio illustrates scale. It is not a measured speedup from removing rollback. Additional price levels also increase the number of open FIFO acquisition lots in this workload. Full copying and reconciliation remain enabled.

## End-to-end local CLI

One in-flight command, same deterministic four-order cycle, zero background levels. Python perf_counter_ns times write, flush and read through the final snapshot over local pipes. Includes process scheduling and rendering. Excludes launch, setup, 200 warm-up commands per trial and shutdown. Five fresh processes, 10,000 measured commands each for memory and 2,000 each for storage. Median of each metric across trials.

| Mode | Orders/s | P50 µs | P95 µs | P99 µs |
|---|---:|---:|---:|---:|
| Matching | 140,277 | 6.916 | 8.792 | 9.833 |
| Funded | 129,100 | 7.583 | 9.250 | 10.209 |
| Funded with journal | 250 | 3,994.334 | 4,164.584 | 4,331.667 |

The journal trial includes state and record checksums and one sync_all per command on the local filesystem. It measures the actual console durability policy. These tests cover a repeatable paired workload. Cancellation bursts, sustained queueing under open-loop arrivals, large sweeps and long-running histories remain outside this baseline.
