# EXCHANGE

**A local electronic exchange and market microstructure laboratory**

[CRASH](#crash) · [Launch](#launch) · [Architecture](#architecture) · [Experiments](#experiments) · [Research data](research/README.md) · [API](gateway/API.md) · [Verification](#verification)

## CRASH

**Was it the selling, or the missing buyers?** In this model it took both.

![CRASH at turn 2,100: a full order book on the left, and the same market without its makers on the right](docs/crash/look/3-split-turn-2100.webp)

*Seed 1 at turn 2,100. Both markets get the same forced selling. On the right, 14 of 15 market makers have left. Height is resting lots, blue bids and amber asks, all from the recorded engine run.*

| Mean of 30 seeds | Neither | Selling only | Makers leaving only | Both |
|---|---:|---:|---:|---:|
| Maximum price fall | 1.06% | 2.65% | 2.63% | **13.69%** |
| Forced lots left unfilled | – | 0% | – | **24.53%** |
| Shock turns with no bids, of 200 | 0 | 0 | 0 | **49.8** |

After the `npm ci` step in [Launch](#launch), run:

```sh
cd terminal && npm run crash
```

It replays the recording in your browser, with no gateway or credentials. A 47-second opening shows both markets, then the result. Space plays and pauses, drag orbits and R resets the view.

More stills: [calm](docs/crash/look/1-calm.webp) · [turn 2,100 without makers](docs/crash/look/2-turn-2100-makers-gone.webp)

**Limits.** The makers are made to leave, so this does not show that real makers would. Forced selling is about twice one maker's ladder, so the direction was close to built in. In 25 of 30 seeds the price reached the last remaining bid, so 13.69% is a floor set partly by the ladder's depth. [Results](docs/crash/RESULTS.md) · [Frozen plan](docs/crash/PLAN.md)

## The laboratory

How does a market respond when its liquidity providers leave? EXCHANGE lets you run the same population twice, withdraw quotes in one market and trace the differences from individual fills to portfolio drawdown. The same Rust matching and settlement code processes orders from the terminal, autonomous traders and controlled experiments.

All instruments, balances and valuations are synthetic. The application runs on loopback and has no brokerage or external market data connection.

![EXCHANGE trading workspace showing ALPHA execution bars, live quote depth and trades](terminal/shots/demo-trading.png)

*ALPHA during a 50-agent run, seed 1977. The chart groups five executions per bar. The resting quotes and 378 prints come from the simulated book.*

## Launch

Tested on Apple Silicon with Rust 1.100.1, Node 24.20, npm 11 and Python 3.9.6. Use a recent stable Rust toolchain with edition 2024 and file locking support. Python is needed for verification and analysis. The browser tests use a locally installed Google Chrome.

Run from the repository root. The first two dependency commands may need registry access on a fresh machine.

```sh
cargo fetch --locked --manifest-path gateway/Cargo.toml
npm ci --prefix terminal --ignore-scripts --no-audit --no-fund
cargo build --manifest-path gateway/Cargo.toml --locked --offline --release
cd terminal
npm run build
npm start
```

If both caches are populated, add `--offline` to the first two commands. Open the printed **127.0.0.1** URL and paste the two temporary credentials together. Keep the launcher output private. Stop with Control-C. A new launch creates fresh balances. For a Rust-only walkthrough run `cargo run --locked --release -- --multi < examples/multi.txt` from the root.

| Key | Workspace | Try it |
|---|---|---|
| 1 | [Trading](terminal/shots/demo-trading.png) | Inspect bids, select a price, place a limit and cancel its unfilled quantity. |
| 2 | [Portfolio](terminal/shots/portfolio.png) | Reconcile available cash, held cash, positions and FIFO P&L. |
| 3 | [Microstructure](terminal/shots/microstructure.png) | Compare cumulative depth and historical quote concentrations. |
| 4 | [System](terminal/shots/system.png) | Inspect queue depth, feed sequence, command rate and mean service time. |
| 5 | [Agents](terminal/shots/demo-agents.png) | Select 50 agents, seed 1977, 50 steps/s and 2,000 steps. Pause midway and select #6. |
| 6 | [Lab](terminal/shots/demo-lab.png) | Choose Circuit breaker, seed 1 and the default settings. Start both arms together. |

For a short manual walkthrough, choose **Load seeded demo** on an empty venue. For reproducible agent results, start from a fresh launcher without the walkthrough or manual orders. LAB pairs always start in isolation. See the [operator guide](RUNBOOK.md) for CLI grammar, durable sessions, controls and troubleshooting.

## Architecture

```mermaid
flowchart LR
  UI[React + TypeScript] -->|REST| G[Axum + Tokio]
  G -->|bounded FIFO| W[Main venue writer]
  A[Seeded scheduler] --> W
  W --> M[MultiSession]
  M --> B[Three price-time books]
  M --> L[Shared cash and FIFO lots]
  W -->|durable mode| J[Synced journal]
  W -->|snapshot + deltas| WS[Private WebSocket feeds]
  WS --> UI
  G -->|experiment blocks| P[Isolated control and treatment writers]
  P --> C[Two fresh MultiSession instances]
  C --> R[Observations and results]
  R --> UI
  R --> D[JSON and CSV analysis]
```

The Rust core has no third-party dependencies. Axum, Tokio and Serde handle transport and serialization in a separate Cargo package. React, TypeScript, Vite and Apache ECharts power the terminal. Python provides independent list-based reference models and statistical checks.

### From order to settlement

1. **Sequence.** The gateway validates the authenticated request and checks the trader-scoped request ID. A single writer assigns a global sequence to each new trading command admitted to the engine. Network arrival order is not a deterministic input.
2. **Reserve.** A limit buy holds quantity × limit ticks × tick value. Market buys hold their full budget. Sellers reserve inventory. ALPHA, BETA and GAMMA share cash and have separate holdings. One tick is respectively 5, 10 or 1 simulated paise.
3. **Match.** Ordered price levels and FIFO queues select the best price and earliest resting order. Matches execute at the resting price. A partial maker retains priority. A self-cross expires the incoming remainder. Unfilled market quantity expires.
4. **Settle.** Transfer cash and units, consume FIFO acquisition lots and release surplus holds. A two-lot ALPHA bid at 500 ticks reserves 5,000 paise. Filling one lot at 498 spends 2,490, leaves 2,500 reserved and returns 10.
5. **Reconcile and commit.** Check total cash, units by asset, order commitments and cost accounting before replacing staged state. A risk rejection advances sequence without committing tentative fills. The durable gateway syncs the receipt before acknowledgement and stops serving on storage failure.

Monetary arithmetic uses integer paise and signed P&L. Financial amounts cross the API as decimal strings. The terminal uses BigInt for exact calculations and floating point for chart coordinates and statistical estimates. Unknown marks stay missing.

## Experiments

![Agent performance, market maker equity and activity at logical turn 1516](terminal/shots/demo-agents.png)

Each active trader has separate cash, holdings and a seeded random stream. One decision occurs per logical turn in shuffled rounds. Makers skew quotes with inventory. Momentum traders follow recent trends, mean-reversion traders respond to standardized deviations, noise traders randomize direction and order type, fundamental traders use private synthetic valuations, and takers demand immediate execution.

LAB changes behavior or trading eligibility through flash selling, maker withdrawal, common panic, valuation shocks, cross-asset cash calls or circuit breakers. Trades alone set prices. A halt allows cancellations and blocks new orders in the affected instrument. Displayed liquidity can be inaccessible.

![Paired circuit breaker experiment with prices, bid depth, drawdown and halt timeline](terminal/shots/demo-lab.png)

*Seed 1, treatment in amber. ALPHA halted after turn 521 and reopened at 572. The top ticker belongs to the separate manual venue.*

### What the paired trials showed

Six comparisons used the same 30 seeds each. Every arm ran 500 baseline, 200 shock and 600 recovery turns with 50 active agents. The table shows means and paired treatment-minus-control effects with exploratory 95% bootstrap intervals.

| Experiment and outcome | Control | Treatment | Mean difference [95% CI] |
|---|---:|---:|---:|
| Withdraw 14 of 15 makers · ALPHA bid lots | 14.22 | 1.37 | −12.85 [−15.09, −10.77] |
| Same withdrawal · maximum drawdown | 2.08% | 2.96% | +0.88 pp [0.54, 1.20] |
| Breaker during flash sales · maximum drawdown | 5.56% | 3.20% | −2.37 pp [−3.10, −1.71] |
| Same breaker · matched lots | 233.80 | 196.17 | −37.63 [−44.70, −30.87] |
| Skew 0 vs 8 under 90% withdrawal · maker inventory deviation | 113.43 | 61.43 | −52.00 [−58.77, −45.27] |

The breaker reduced trading opportunities. Recovery was observed in 18 controls and 21 treatments. The remaining paths were censored at 600 recovery turns. All four inventory comparisons had maker profit intervals spanning zero. Seeds recur across comparisons and intervals are unadjusted for multiplicity. These results apply to this synthetic model. They cannot establish a real trading edge or the effectiveness of an exchange rule in actual markets.

[Methods and all comparisons](research/README.md) · [Raw observations](research/runs.jsonl.gz) · [Per-arm outcomes](research/paired.csv) · [Summary statistics](research/summary.csv)

### Reproduce the campaign

After building, from the repository root, run the read-only statistical check and then generate a fresh archive. Use the recorded Node version for byte comparison. Compression and float formatting can vary across toolchains.

```sh
python3 research/check_release.py
out=$(mktemp -d)
(cd terminal && node studies.mjs - "$out/repeat.gz")
python3 research/audit.py "$out/repeat.gz"
cmp research/runs.jsonl.gz "$out/repeat.gz"
```

## Performance

Selected historical release measurements on an Apple M5 with 16 GiB RAM. Each row is the median of five trials. Core workloads used 100,000 orders per trial. Gateway trials used one outstanding loopback request at a time, 10,000 orders in memory or 1,000 durable. The earlier single-book measurements exclude networking and UI.

| Workload | Orders/s | P50 | P99 |
|---|---:|---:|---:|
| Matching only, zero background levels | 17,955,472 | 42 ns | 42 ns |
| Funded, 256 accounts and 256 background levels | 83,532 | 11.88 µs | 13.71 µs |
| HTTP acknowledgement, two accounts in memory | 13,018 | 73.50 µs | 88.42 µs |
| HTTP acknowledgement, sync per order | 241 | 3.99 ms | 5.12 ms |

The matching timer is near clock resolution. These serial workloads measure different boundaries and do not establish saturation capacity. The paired Rust harness took 1.001 s for 10,000 turns per arm with 100 active traders per arm in one trial, including serialization and excluding sockets. [Benchmark methods, raw trials and P95](benchmarks/README.md) · [Copy and memory profile](research/README.md#resource-profile)

## Verification

The release checks cover 39 core Rust tests and 12 regular gateway tests in each profile, three opt-in experiments, 19 fixed Python tests and four campaigns of 100,000 requests each. Live checks include 14 gateway cases and four browser workflows. The separate research check reconciles 360 arms and 54 statistical summaries. [Release evidence and outstanding checks](RELEASE.md) distinguish current results from earlier milestones.

Run the [backend and browser suites](RUNBOOK.md#verify). The browser tests launch isolated local servers and regenerate tracked screenshots. Use a disposable checkout to preserve the originals.

## Repository map

| Path | Responsibility |
|---|---|
| [src](src) | Matching, ledger, multi-asset sessions, journals and CLI |
| [gateway/src](gateway/src) | Authenticated REST, sequencer, feed, agents and paired simulation |
| [terminal](terminal) | Six workspaces, wire model, charting and Chrome automation |
| [tests](tests) | Rust acceptance cases, Python oracles, replay and generated inputs |
| [research](research) | Campaign observations, methodology and independent statistical verification |
| [benchmarks](benchmarks) | Measurement drivers, workloads and raw results |
| [examples](examples) | CLI input and core benchmark harness |

## Limits and release status

- Local simulated trading only. No TLS, public deployment hardening, margin, short selling, fees or real market integration. Both user tokens can control the shared agent simulation.
- The writer clones full state for rollback. Manual histories and retry records grow with the session. Journal recovery replays from the beginning. Checksums detect accidental damage without authenticating records.
- LAB caps each arm at 100 agents and 10,000 turns. Browser results are temporary. Export before resetting, switching accounts or reloading. The main AGENTS run requires a launcher restart to start fresh.
- Timing is logical. Bars group executions, quiet markets can retain stale prices and the simplified halt has no reopening auction.

Original EXCHANGE code is available under the [MIT License](LICENSE). Dependencies retain their [upstream licenses](DEPENDENCIES.md).

[Proposed v1.0.0 notes](RELEASE_NOTES.md) · [Release checklist](RELEASE.md) · [Changelog](CHANGELOG.md) · [Interview guide](INTERVIEW_GUIDE.md) · [Learning journal](LEARNING.md) · [Roadmap](ROADMAP.md)
