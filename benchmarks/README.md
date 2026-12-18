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

## Phase 5 loopback gateway

Measured 19 December 2026 on the Apple M5 MacBook, 10 cores, 16 GiB, macOS 27.2.1 build 26B131. Native Rust 1.100.1, gateway and Python socket helper at b10f45b, locked release profile with overflow checks. CPython 3.9.6 driver. Localhost TCP, HTTP/1.1 keep-alive, no TLS. No CPU pinning, power control or background-load isolation. The example client subsequently gained truncated-frame checks and a reconnect wrapper. The benchmark still uses the low-level stream directly. Use [trial results](gateway.csv) and [driver](../gateway/bench.py) separately from the Phase 3 experiments.

```sh
source "$HOME/.cargo/env"
cargo build --locked --offline --release --manifest-path gateway/Cargo.toml
python3 gateway/bench.py
```

Five fresh processes per mode, 100 warm-up orders each. One in-flight order, prebuilt bodies and distinct request IDs. Each four-order cycle posts a one-lot ALPHA ask at 2000 ticks and takes it with a 10000-paise market buy, then swaps accounts. Zero or one resting level. Two funded traders, no rejects, one trade per two orders. 105,000 measured requests total. Each cell is the median of its metric across five trials. Per-trial percentiles use nearest rank.

| Measurement | Orders/trial | Orders/s (range) | P50 µs | P95 µs | P99 µs |
|---|---:|---:|---:|---:|---:|
| HTTP in-memory ACK | 10,000 | 13,018 (12,996–13,043) | 73.500 | 82.625 | 88.417 |
| In-memory WebSocket visibility | 10,000 | 10,256 (10,164–10,297) | 63.250 | 72.709 | 81.042 |
| HTTP durable ACK | 1,000 | 241 (233–245) | 3,993.250 | 4,932.209 | 5,122.667 |

Python perf_counter_ns starts immediately before each HTTP request. HTTP latency ends after reading the entire response body, before parsing JSON. Those trials have no feed subscribers. Durable mode includes canonical state checksums and one file sync per order. The separate feed trial has one authenticated subscriber. Timing ends at the decoded WebSocket update, then the client reads the HTTP reply before continuing. Either transport can deliver first. These measurements describe different endpoints and client work. Their difference cannot isolate network overhead.

Throughput counts all measured orders divided by total loop time including response validation. Each trial checked sequences and expected dispositions. This serial test includes Python and OS scheduling, excludes startup and recovery and imposes no independent arrival schedule. It does not establish saturation capacity, tail latency under bursts, heavy books or many subscribers. Session copying and durable checksumming scale with growing history. The shorter durable workload also has a shorter history.

## Phase 7 · Agent laboratory

Gateway revision 95b21b1, Apple M5 development Mac (10 cores, 16 GiB), macOS 27.2.1, Rust 1.100.1 native release with overflow checks. Run from the repository root.

```sh
source "$HOME/.cargo/env"
cargo test --manifest-path gateway/Cargo.toml --offline --locked --release -- --ignored --nocapture --test-threads=1
```

### Population measurements

[Trial data](agents-trial.csv) from three runs per active population. The same seed 1977 and 30/10/10/20/10/20 percent mix in maker, momentum, reversion, noise, fundamental and taker order. All trials pre-fund the same 102 accounts including the two humans. Each measures 2,000 consecutive unpaced decisions in a fresh session with horizon 2,001 to exclude terminal cleanup. Median elapsed time, rates calculated from that median. Commands include agent cancels, submissions and rejects. Trade counts count each match once.

| Active | Elapsed ms | Decisions/s | Commands | Commands/s | Trades |
|---:|---:|---:|---:|---:|---:|
| 10 | 35.123 | 56,944 | 2,974 | 84,675 | 1,027 |
| 50 | 40.157 | 49,804 | 2,652 | 66,040 | 1,399 |
| 100 | 47.823 | 41,821 | 2,628 | 54,952 | 1,387 |

Rust Instant covers Writer::advance including shuffled scheduling, decisions, cancellations, full-copy risk and settlement, receipts, agent statistics and equity sampling. No pacing sleeps, WebSocket subscribers, UI rendering, HTTP polling, persistence or final audit in the timed region. No explicit warm-up or CPU isolation. The ledger capacity stays fixed. Varying the active population changes strategy interaction, outstanding depth, fill mix and sampling work. This is a short repeatable exercise. The wall-clock lab limits the target to 100 turns/s, and actual cadence includes processing and timer overhead.

### Inventory experiment

[Thirty paired seeds](agents-pair.csv), 1 through 30, ten agents each, 600 decisions per run and the default parameters. For the three makers, sum abs(final units − 40) over the nine maker-symbol positions. Compare skew zero with skew three, which shifts the center by three ticks per ten excess units before integer truncation. Both variants use the same seed for scheduling and the same private streams. The execution paths change in response to different orders.

Mean absolute terminal deviation totaled 39.4 lots with symmetric quoting and 25.4 with skew. The skew variant ended lower in 28 pairs, higher for seed 3 (15 versus 13), and tied for seed 8 (17 each). This descriptive result is specific to this generator, metric and horizon. It says nothing on its own about expected profit or external markets.
