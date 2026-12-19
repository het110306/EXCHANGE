# Project Exchange · progress and acceptance criteria

**Phases 0–8 implemented. See the [release checklist](RELEASE.md). [Launch the agent lab](RUNBOOK.md#phase-7--agent-laboratory).** [Run the local gateway](RUNBOOK.md#phase-5-quick-start). [Run the multi-instrument CLI](README.md) or inspect [measured Phase 3 performance](benchmarks/README.md). Target V1 date is 23 December 2026. All instruments and funds are synthetic.

Read [LEARNING.md](LEARNING.md) for the rulebook and [PROJECT_PLAN.md](PROJECT_PLAN.md) for the full design. This roadmap splits the earlier phases into smaller demonstrations. Update progress, acceptance evidence and learning notes together at each milestone. Keep each change independently reviewable.

## Phase 0 · specification

- [x] Identify local prerequisites and any gaps.
- [x] Specify the instrument, priority, lifecycle, sequencing, risk boundaries and overflow policy.
- [x] Work through more than 12 input scenarios with expected results across 1A–2A.
- [x] Define the Rust and Python verification boundary.
- [x] Obtain approval before starting 1A.

### Environment inspected on 18 December 2026

| Check | Observation |
|---|---|
| Host | Apple Silicon arm64, macOS 27.2.1 |
| Rust | Stable rustc 1.100.1, Cargo 1.100.1 and native aarch64-apple-darwin standard library installed through rustup |
| Native tools | Command Line Tools present, Apple Clang 21.0.0 and macOS SDK located |
| Python | System Python 3.9.6. Standard library imports for testing, random input generation and subprocesses succeeded. Keep the model compatible with this interpreter. |
| Git | 2.54.0, branch main, no commits at inspection |
| Optional tools | rustfmt and Clippy components absent. Neither is a prerequisite for 1A. Ask before adding either. |

Rust was absent from the initial shell PATH. Loading the existing environment with `source "$HOME/.cargo/env"` made `rustc --version` and `cargo --version` work in that shell. No persistent edits made. Version and path checks only. Phase 1A subsequently verified compilation and linking in both profiles. No external crates, Python packages, Node, database or services needed for the first milestones.

## 1A · first working demonstration

**Goal** — enter four limit orders, watch trades and queue changes immediately, and independently check every step. Budget one small review for the Rust library and fixtures, then one for the thin terminal adapter and Python comparison. Stop after this demo for review.

- [x] One Cargo package, one library and a synchronous stdin/stdout executable. One in-memory SIM book. No runtime dependencies beyond the standard library.
- [x] Accept only `LIMIT <trader> <BUY|SELL> <lots> <price_ticks>`. Uppercase keywords, whitespace-separated fields, one nonblank line per command. No comments, clock, generated liquidity or background tasks.
- [x] Apply price-time priority, crossing at the resting price, partial execution, remainder insertion, self-cross prevention, input checks and sequence exhaustion rules from the [rulebook](LEARNING.md).
- [x] Print a sequenced outcome for each line. List trades in order with maker ID, taker ID, lots and ticks. Finish with Filled, Rested(lots), Expired(lots, reason) or Rejected(reason). Show both sides after every command, including rejects. Sort bids descending, asks ascending and queues oldest first. Include IDs, owners and remaining lots. No timestamps. EOF ends the run.
- [x] Independently implement a Python flat-list matcher using linear best-price selection and integer arithmetic. Use the standard library to feed the same lines to the CLI and compare normalized outcomes and complete queues after each command. No shared matching or parsing logic. Check both against the hand results below.
- [x] Pass the fixed cases in debug and release builds. Repeating a trace twice yields byte-identical CLI output. Include a short command guide, the demonstration input and observed results in the review.

**Outside 1A** — market orders, cancellations, account balances, network access, durable storage, agents, performance tuning and charts. A crossing limit order already demonstrates real matching.

### Demonstration input

```text
LIMIT 11 SELL 4 2000
LIMIT 22 SELL 3 2000
LIMIT 33 BUY 5 2002
LIMIT 44 BUY 3 2001
```

Expected output semantics are the four rows in [the worked example](LEARNING.md#3-work-through-an-example-in-integer-ticks). In particular, #3 takes 4 from #1 then 1 from #2. After #4 only a bid for 1 at 2001 survives. No cash balance is printed.

### Fixed acceptance cases

Each row starts empty with command 1 unless explicitly seeded. In this table only, S11(4@2000) abbreviates trader 11 selling 4 lots at 2000 ticks. B is buy. Arrows separate commands. #n is an order ID. Any unmentioned side ends empty. Every noncrossing limit rests in full and every fully executed incoming order ends Filled.

| ID | Commands | Required result |
|---|---|---|
| A1 | B1(2@99) → S2(3@101) | No trades. Bid #1 × 2 at 99 and ask #2 × 3 at 101. |
| A2 | S1(3@100) → B2(3@100) | One trade #1 → #2 for 3 at 100. Empty book. |
| A3 | S1(2@101) → S2(1@100) → B3(2@105) | #2 supplies 1 at 100 before #1 supplies 1 at 101. #1 retains 1 at 101. |
| A4 | B1(2@99) → B2(1@100) → S3(2@95) | #2 buys 1 at 100 then #1 buys 1 at 99. #1 retains 1 at 99. |
| A5 | Four-line demo above | All three trades and four snapshots match the worked example. |
| A6 | S1(4@100) → S2(3@100) → B3(2@100) → B4(3@100) | #3 takes 2 from #1. #4 takes 2 from #1 before 1 from #2. #2 retains 2. |
| A7 | S1(1@100) → S2(2@102) → B3(3@101) | Only #1 trades at 100. Bid #3 × 2 at 101 and ask #2 × 2 at 102. |
| A8 | S1(2@100) → S2(3@100) → S3(1@100) → B2(6@100) | #1 sells 2. Expire 4 with SelfTrade. #2 × 3 remains ahead of #3 × 1 at 100. |
| A9 | B1(2@100) → S1(1@100) → S1(1@101) | #2 expires 1 with SelfTrade. #1 remains for 2 and #3 rests for 1. |
| A10 | B1(0@99) → B1(1@99) → S2(1@0) | Reject #1 and #3 with ZeroValue. Only bid #2 × 1 at 99 remains. |
| A11 | B1(4294967295@4294967295) → B1(4294967295@4294967295) → S2(1@4294967295) | Before sell, level total 8,589,934,590. #1 buys 1 at 4294967295. Queue now #1 × 4294967294 then #2 × 4294967295. |
| A12 | Blank line, then raw lines listed below | Blank consumes no ID. Five rejects consume 1–5 and leave the book empty. Valid bid receives #6. |
| A13 | Library test only, seed next sequence to 2⁶⁴ − 1, then B1(1@99) → S2(1@99) | First rests with maximum ID. Stop with SequenceExhausted before applying second. No trade or wrap. |

A12 input after the blank line, with expected reasons in order of appearance — Syntax, InvalidInteger, OutOfRange, OutOfRange, ZeroValue, then Rested(1).

```text
LIMIT 1 HOLD 1 99
LIMIT 1 BUY -1 99
LIMIT 1 BUY 4294967296 99
LIMIT 18446744073709551616 BUY 1 99
LIMIT 0 BUY 1 99
LIMIT 1 BUY 1 99
```

After each command check positive live remainders, unique IDs, strictly increasing sequence within each level, no empty levels, no crossed quotes, no self-trades, valid execution prices and per-order quantity conservation. A13 uses a test-only initial state in each model. Never expose a sequence override in the CLI.

### Verification record · 18 December 2026

Run from the repository root. The CLI instructions and five hands-on experiments are in [LEARNING.md](LEARNING.md#phase-1a--from-command-to-queue).

```sh
source "$HOME/.cargo/env"
cargo test --offline --locked
cargo test --offline --locked --release
python3 tests/verify.py
```

| Check | Observed |
|---|---|
| Rust debug and release | 13 passed in each profile, zero failures. A1–A12 run the executable against [hand-written transcripts](tests/cases.txt). A13 uses the library's private state. |
| Python | Three unittest groups passed. A1–A12 cover 40 nonblank commands and 14 trades. Each Rust transcript matched the [flat-list model](tests/reference.py) and the hand results exactly. |
| Repeatability | Each of 12 CLI cases and one additional rejection trace ran twice per profile, 52 CLI runs in total. Output was byte-identical within each pair and across profiles. |
| Sequence exhaustion | Both models independently accepted the last valid ID and refused the crossing order that followed. No CLI override exists. |
| Rejections | The extra trace exercised all four errors with both sides populated. Only sequence advanced. A subsequent buy filled the original oldest ask, with the bid and later ask intact. |
| A5 | Three trades of 4, 1 and 2 lots at 2000 ticks. Final bid #4 has 1 lot at 2001. No asks remain. |

**Order book checks.** The Python verifier audits the actual Rust output after each command, checking price order, queue order, unique IDs, positive live sizes, uncrossed quotes, owners, trade prices and per-order lots. A partially filled maker retains its ID. The audit looks at every snapshot, including those after rejects.

**Financial checks deferred.** Quantity accounting here means original lots = filled + live + expired for each accepted order. There are no accounts, reserves, balance transfers or inventory records yet. Cash and inventory conservation tests belong to Phase 2.

## Milestone gates after 1A

Each milestone requires its own tests and a matching extension of the Python oracle where trading behavior changes. Keep prior traces passing.

| Status | Milestone | Demonstration and acceptance gate |
|---|---|---|
| [x] | 1B · Cancel | Three sells of 2 at 100 from traders 1, 2, 3. Trader 9 cancelling #2 gives NotOwner. Trader 2 cancels #2 for 2. Repeat gives UnknownOrder. A fourth trader buying 3 takes 2 from #1 then 1 from #3. Cancelling filled #1 fails. Trader 3 cancels the last unit and the level disappears. |
| [x] | 1C · Market | Empty market sell of 3 expires 3 with NoLiquidity. Against bids 2 at 101 and 1 at 100, sell 5 trades 2 then 1 and expires 2. Reproduce both budget examples in LEARNING.md and reject a zero budget. Verify market self-cross expiry. |
| [x] | 1D · Generated comparisons | Run 100 fixed seeds × 1,000 commands. Save the first divergence with its shortest failing input prefix. Compare complete outcomes, queues and invariants after every command. |
| [x] | 2A · Holds | With ₹100 and no holdings, a buy for 2 at 1000 ticks reserves ₹100. Another buy for 1 at 1 tick and a sell for 1 both fail for insufficient available assets. Cancel the first bid and restore ₹100. |
| [x] | 2B · Settlement | A funded seller offers 1 at 1900 ticks. Buyer with ₹200 bids for 2 at 2000. Buyer ends with 1 unit, ₹100 held and ₹5 available after spending ₹95. Cancel to free all ₹105. Reconcile both parties and test budget releases. |
| [x] | 3A · Replay | Capture initial state and command history. Replay 100 seeds × 1,000 commands, comparing exact ordered results and canonical state with Python. Verify duplicate request handling once explicit request IDs are introduced. |
| [x] | 3B · Baseline | Report reproducible local throughput and latency distributions separately for the core and CLI. Document compiler settings, workloads, command counts, repetitions and variability. |

The network gateway and terminal have separate gates after Phase 4. See the [long-term phases](PROJECT_PLAN.md#5-learning-roadmap-and-release-gates). The simulator remains local and uses simulated money throughout.

### Phase 1B verification

[Cancellation fixtures](tests/cancel.txt) B1–B3 cover ownership, FIFO, head and tail removal, partial remainders, level pruning, stale IDs and validation. All 16 Rust tests passed per profile. All four Python groups passed, including repeatability and full transcript comparison. Use the Phase 1A verification commands above.

### Phase 1C verification

[Market fixtures](tests/market.txt) C1–C8 cover empty depth, multi-level sweeps, exact and insufficient budgets, both self-cross directions, precedence, invalid commands and maximum-width numbers. All 24 Rust tests passed per profile and all five Python groups passed. Budget checks use paise. No Phase 2 balances are involved.

### Phase 1D verification · 18 December 2026

Run from the repository root with the existing Rust environment and Python 3.9.6. No additional packages are required.

```sh
source "$HOME/.cargo/env"
cargo test --offline --locked
cargo test --offline --locked --release
python3 tests/verify.py
python3 tests/generated.py
```

- Rust passed 26 tests per profile. The six Python groups passed. [D1 and D2](tests/regression.txt) cover level reuse after a partial fill and cancellation, stale IDs and a one-paise shortfall at maximum size and price.
- Seeds 0–99 produced 100,000 commands in 100 fresh sessions. Each stream ran twice in each profile. All four Rust outputs matched the Python reference byte for byte. The shared output passed a separate invariant audit at each command. Zero discrepancies.
- Input SHA-256 for concatenated scenarios in seed order was `fe92a502425bdc89f37d9561814e989be9db3896bd90800bec1d74e4d2fe65dd`.
- An isolated fault injection into a test transcript at command 2 confirmed that the failure recorder saved exactly the two-command prefix. This check used a temporary directory.

| Per-command disposition | Count |
|---|---:|
| Rested | 39,349 |
| Filled | 17,862 |
| Cancelled | 6,067 |
| Expired | 18,028 |
| Rejected | 18,694 |
| Total | 100,000 |

The scenarios generated 44,944 trades. Expiries comprised 8,406 NoLiquidity, 5,182 Budget and 4,440 SelfTrade. Counts are per input stream, excluding repeat executions. These tests cover order quantities and budget ceilings. That campaign exercises the matching-only harness. See Phase 2 for the separate funded campaign.

## Phase 2 · Accounts, reservations, risk and settlement · 19 December 2026

- [x] Create simulated endowments before START. Freeze totals at START. Reject duplicates, invalid basis, overflow, unknown traders and late creation.
- [x] Hold available cash or SIM units before matching. Reject unfunded full requests and prevent double spending. Reconcile holds against live orders.
- [x] Settle executions in one in-memory transaction. Test a forced failure on the second fill, preserving both original queues, index, accounts and mark.
- [x] Verify refunds after improvement, cancellation, partial execution, budget expiry, insufficient depth and self-cross prevention.
- [x] Report FIFO cost, realized and unrealized P&L and marked equity. Use NA when inventory has no last trade.
- [x] Retain Phase 1 tests and separately audit at least 100,000 funded commands.

### Reproduce the results

```sh
source "$HOME/.cargo/env"
cargo test --offline --locked
cargo test --offline --locked --release
python3 tests/verify.py
python3 tests/generated.py
python3 tests/verify_funded.py
python3 tests/generated_funded.py
```

| Gate | Observed result |
|---|---|
| Rust | 34 passed in each profile, zero failed. All 26 original tests remained intact. |
| Python fixed comparisons | All six matching-only groups and five funded tests passed against both binaries. |
| Original campaign | The 100,000-command Phase 1D run retained its original digest and 44,944 trades. |
| Funded campaign | Seeds 1000–1099, 16 accounts each, 1,000 trading commands per session. Both profiles matched Python for every report, order book and portfolio. Zero discrepancies. |

CREATE, START and inspection commands are excluded from the 100,000 trading requests. Baselines come solely from starting allocations. After each trading request the audit checked total cash, total units, per-account availability and holds, and marked equity when defined. The 100,000 unique requests produced 33,158 trades. Counts below exclude the second profile's repeat.

| Disposition | Count |
|---|---:|
| Rested | 29,081 |
| Filled | 13,119 |
| Cancelled | 4,651 |
| Expired | 14,470 |
| Rejected | 38,679 |

Among rejects, 9,657 were InsufficientFunds and 8,833 were InsufficientInventory. Expiries included 5,114 Budget, 6,087 NoLiquidity and 3,269 SelfTrade. Requests include deliberately invalid and underfunded cases.

Funded input SHA-256 including setup and inspections, Python 3.9.6, was `56fbd98be99bb996c86b90b9d709db3555378cebd85d87b7bc146947845f8fe9`. Use `python3 tests/generated_funded.py --seed 1004` for one scenario or add `--emit` to print its CLI input. On a per-command divergence the verifier writes the prefix to `target/funded-failure-<seed>.txt`.

**Remaining boundary.** Single SIM instrument, simulated endowments, zero fees, immediate settlement and in-memory rollback. No persistent sessions, authentication, network or frontend. Phase 3 adds recording as a separate option.

## Phase 3 · Local journals and performance · 19 December 2026

- [x] Record setup, trading requests, rejections and observations in versioned, checksum-chained batches. Sync before responding. See [durability and recovery](LEARNING.md#durability-boundary).
- [x] Four [recovery tests](tests/replay.py) passed, including process termination, lock contention, six different tail cuts, replay divergence and refusal to modify complete corrupt records.
- [x] Verified 100 Python-encoded matching journals with 1,000 commands each. Every ordered output and per-command state digest matched Rust replay. The funded demo also matched after restart. No explicit client retry IDs yet.
- [x] Original 34 Rust tests passed per profile, 11 Python fixed groups passed and both previous 100,000-request campaigns reproduced their digests.
- [x] [Measured workstation baseline](benchmarks/README.md) with the full-copy design unchanged. Release benchmark data covers core orders, isolated clone plus destruction, and serial CLI round trips with and without durable recording.

Build the release binary, then run `python3 tests/replay.py` and `python3 tests/replay.py --campaign`.

## Phase 4 · Synthetic instruments and shared risk · 19 December 2026

- [x] ALPHA, BETA and GAMMA have separate FIFO books, marks and ordered execution histories. Unit tick sizes are 5, 10 and 1 simulated paise respectively.
- [x] One sequencer and one cash balance per trader cover all symbols. Independent inventory, cost lots and sell holds reconcile to each instrument's opening supply.
- [x] Test overlapping buys, cancel on the wrong book, reuse of proceeds, independent marks, partial release, self-crosses, maximum inventory and missing valuations.
- [x] Verify restart and replay across active orders, history, marks, accounts and aggregate P&L. The 13-record [multi demo](examples/multi.txt) reproduced stdout and its final state 4c354efd8b282f16 and chain 402a81fecf6bfc1d. The original [Phase 3 V1 fixture](tests/phase3-v1.log) also verified unchanged.
- [x] 38 Rust tests per profile and 19 fixed Python tests/groups passed. Repeated both earlier 100,000-command campaigns and the 100,000-record replay check. See [verification commands](RUNBOOK.md#verify).

[The multi-instrument campaign](tests/verify_multi.py) ran seeds 2000–2099 with six funded accounts per session and 1,000 trading requests per seed, excluding setup and inspection. The input SHA-256 including inspection commands was `6c1b7c1e089556defb4d322f1c1abe03e7eb8df1353fa544051dbda2b57e203a`. Each debug and release report, all books, portfolio snapshots and final histories matched the independent Python model. No global cash, per-symbol inventory, hold or equity discrepancies.

| Synthetic symbol | Trades |
|---|---:|
| ALPHA | 13,670 |
| BETA | 11,752 |
| GAMMA | 14,091 |
| Total | 39,513 |

5,474 trading requests failed the cash check and 5,724 failed the inventory check as expected. These are simulated test workloads. The benchmark table describes the earlier single-instrument Phase 3 build. Phase 4 ended at the CLI boundary.

## Phase 5 · Local gateway · 19 December 2026

- [x] Route authenticated HTTP entry, cancellations and reads to the existing MultiSession. Bind only to 127.0.0.1. Validate exact integer strings and reject attempts to supply an owner.
- [x] Race 16 concurrent orders and 12 identical requests. The latter returned one outcome and 11 duplicate hits. Two 75,000-paise bids against 100,000 on different symbols produced one hold and one InsufficientFunds. A separate ownership test rejected cancellation by a different trader.
- [x] Publish a consistent snapshot, per-sequence price changes, trades, statistics and isolated private views. Rebuild after a skipped update, compare reconstructed depth after each cancellation and verify an engine rejection advances the stream exactly once.
- [x] Exercise bounded queue rejection, writer failure and slow-consumer recovery in Rust. A reader held for 65 events over a 64-message buffer observed a gap and recovered a matching snapshot plus the next delta.
- [x] Discard an HTTP acknowledgement after WebSocket publication, kill the server, resume and retry. Recover original results for fills and rejects, trim a torn suffix, refuse complete corruption and continue at the next sequence.
- [x] Record five trials each of local HTTP memory, socket visibility and HTTP durable performance. [Method and results](benchmarks/README.md#phase-5-loopback-gateway).

**Verification.** 38 existing Rust tests and four gateway tests passed in each profile. All 19 existing fixed Python groups and eight [live gateway tests](gateway/verify.py) passed. All four previous 100,000-command campaigns passed, preserving the matching, funded and multi input digests and verified replay. The [self-contained demo](gateway/demo.py) printed one two-lot trade and three sequenced outcomes with one duplicate. See [build and test commands](RUNBOOK.md#verify).

**Remaining limits.** Fixed local two-account setup, static bearer credentials, no public deployment. Command and broadcast buffers are bounded. Session histories, retry entries, open connections and full snapshots have no global memory cap. Recovery starts from record one. Health readings share the command queue. Phase 6, networking beyond localhost and autonomous agents have not started. V1 target remains 23 December 2026.

## Phase 6 · Trading terminal · 19 December 2026

- [x] [Launch](RUNBOOK.md#phase-6--trading-terminal) a loopback React, TypeScript and Vite production preview with a fresh Rust gateway. No backend or matching rule changes.
- [x] Watch three symbols, inspect ECharts execution bars, volume, depth, observed liquidity, ordered tape and live market metrics. Submit and cancel against funded accounts.
- [x] Seed 1977 issued 1,488 real simulator commands including 80 cancels. ALPHA produced 401 executions and 801 lots. Account 01 ended with ₹233.71 available, ₹370.98 held, ₹1,006.81 equity and ₹6.81 realized gain.
- [x] Production build passed. Chrome at 1440 × 900 exercised invalid and valid login, loading, empty state, seeding, charts, switching, funds and inventory rejection, double-click protection, placing, cancelling, filling, disconnect and a simulated gap. Compared volume, VWAP and equity with REST. [Browser test](terminal/verify.mjs) and [12 calculation and sequence assertions](terminal/calculations.mjs) passed. Fixed clipped portfolio metrics during visual inspection.
- [x] 38 core and four gateway Rust tests passed per profile, 19 fixed Python groups and eight network tests passed. The earlier long campaigns were not repeated for these frontend-only changes.

**Limitations.** The market tape reports sequence and order IDs without timestamps or trader-level side attribution. Bars use fills and the heatmap uses only locally observed depth. Account switching opens a fresh stream. Credentials and any pending retry are held in tab memory. The launcher is for a trusted local user with both account tokens. The production bundle triggers Vite's chunk-size warning (853.36 kB JS, 284.33 kB gzip). History backfill, full trade list rendering and chart recreation on updates can become expensive. No sustained frontend load test. Phases 7 and 8 remain pending.

## Phase 6.1 · Institutional financial workstation

- [x] Replace card-based watchlist and wide controls with a ticker, command navigation, adjustable trading divider, execution ticket, order notionals, synchronized chart reads and persistent status.
- [x] Add optional cumulative VWAP and 10/20-bar moving averages, portfolio weights, depth analysis, execution-size distribution, and gateway monitoring. No Rust changes or added dependencies.
- [x] TypeScript and Vite production build passed. JS bundle 864.22 kB minified and 287.73 kB gzip. The Vite size warning remains.
- [x] 16 model assertions passed and Chrome completed the Phase 6 trading workflow through sequence 1493, including duplicate-click suppression, account isolation views, risk rejections, market execution, cancellation, socket closure and injected gap recovery. Tested command navigation, divider resizing and overlays. The browser suite now launches its own isolated gateway because the standard port was occupied.
- [x] [Actual captures](RUNBOOK.md#phase-61--institutional-workstation) at 1280 × 800 and 1440 × 900. Trading, depth, liquidity, portfolio, microstructure and system passed 12 fit and scroll checks. Additional crosshair capture at 1440 × 900. Only the frontend checks were repeated for 6.1.

Browser history and panel settings are local to the current view. The session badge tracks demo initiation within this login. Durable recordings do not carry a seed flag. System charts show process averages. Full historical backfill and chart recreation on updates remain scaling limits. Phase 7 awaits approval.

## Phase 7 · Autonomous agents and artificial markets

- [x] Six signal families, configurable populations, independent pre-funded accounts, a shuffled logical scheduler and finite pacing. [Rules and units](LEARNING.md#phase-7--artificial-markets).
- [x] Reproduce the same full canonical engine state and agent report at different speeds in the deterministic step harness. Confirm a different seed diverges. Compare two independent 100-step API runs. Exercise manual maker fills, manual entry while running and both unfunded buy and sell rejections.
- [x] Independently sum cash, per-symbol inventory and live commitments. In a 100-agent 10,000-step test the engine processed 13,492 commands and 6,848 trades. Verified at most two live orders per agent per symbol and rolling 120-entry limits. The maximum configured autonomous work is 40,600 commands including final cleanup. A single writer deadline prevents timer backlog.
- [x] [Experiment results](benchmarks/README.md#phase-7--agent-laboratory) cover 10, 50 and 100 active agents and 30 paired inventory experiments.
- [x] 38 core and nine regular gateway Rust tests passed per profile. Both opt-in experiments ran separately in release. All 19 fixed Python groups, eight previous network tests, three lab tests and all four earlier 100,000-command campaigns passed.
- [x] Production build, 16 calculation assertions and both Chrome workflows passed. [AGENTS at 1440 × 900](terminal/shots/agents.png) and [1280 × 800](terminal/shots/agents-1280.png) show a paused 50-agent run. The browser submitted a manual limit during the run and checked selection, stepping, stop and layout. Original trading, login, risk, reconnect, gap recovery and layout tests passed.

Limits include one bounded in-memory experiment per process, no persistent agent scheduler state, browser polling every 600 ms while the workspace is active and an unchanged Vite size warning (872.77 kB JS, 290.48 kB gzip). Autonomous growth is bounded by the turn limit. The original manual history and retry cache still grow with manual requests. Full-state copies and scanning active portfolios remain deliberate costs. No claim of calibration to real markets. Phase 8 awaits approval.

## Phase 8 · Market crisis laboratory

- [x] Six configurable interventions on isolated funded writers, token-scoped bounded admission, cursor validation, cleanup and fresh reset. Breaker testing checked cancellations, absence of admitted ALPHA orders while halted and reopening. No changes to core matching or settlement.
- [x] [Three studies](research/README.md), six comparisons, seeds 1–30, 360 arms and 468,000 turns. Repeated the entire batch and compared gzip files byte for byte. Python independently reconstructed statistics, marks, aggregate equity and final P&L, including 18 additional validation arms across the remaining scenarios and an empty book. Rust checked individual drawdowns, cash, inventory and commitments.
- [x] 38 core and 12 regular gateway Rust tests passed in both debug and release. All three opt-in release experiments also passed. 19 fixed Python tests, four earlier campaigns of 100,000 commands each, eight gateway and three agent network tests passed.
- [x] Production TypeScript and Vite build passed with the existing large bundle warning (894.66 kB JS or 298.32 kB gzip). 16 prior calculation checks, missing-data checks and all three Chrome workflows passed. The first LAB run used a case-sensitive button selector and the next detected a four-pixel overflow on the smaller screen. Corrected both and verified [1440 × 900](terminal/shots/lab.png) and [1280 × 800](terminal/shots/lab-1280.png), keyboard and command access, paused manual trading on the main venue, resume, exports, stop and reset.
- [x] [Measured resource costs](research/README.md#resource-profile) through 10,000 turns per arm for 10, 50 and 100 agents. Keep full-copy rollback.

Limits include finite uncalibrated synthetic scenarios, no manual intervention inside research pairs, pull-based pacing, in-memory state and browser-bound results until export. The original manual history remains unbounded. The release audit and publication are separate decisions.

## V1 · Final audit

The [release checklist](RELEASE.md) records the verification boundary and remaining gates. The [interview guide](INTERVIEW_GUIDE.md) follows one order through the system. See the [changelog](CHANGELOG.md) for audit corrections and compatibility.
