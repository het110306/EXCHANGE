# Project Exchange

**Architecture approved · simulated funds only**

## 1. What we are building

Build a local laboratory for answering a question that a conventional backtest usually takes for granted. **Given the orders already in the market, what would actually happen to my order?**

In OpenTerm you observed a market. In a backtest you could assume an execution price. Here we control the rules that generate executions. A trading agent can be right about price direction and still lose money because it waited behind other orders, crossed a wide spread or moved the price against itself.

The first demonstration should fit on a single terminal screen. Load a short scenario, advance one command at a time, inspect both sides of the book and see each fill change two accounts. Restart and reproduce every outcome. Later, run the same scenario against market makers, withdraw liquidity and measure what changed. Every displayed number should be traceable to a specific input, event or documented calculation.

### Scope by release

| Tier | Capabilities | Evidence of completion |
|---|---|---|
| **MVP** | One fictional spot instrument, one continuous session, fully displayed book, limit and market orders, partial fills, full cancellation of remaining quantity, funded simulated accounts, cash and inventory reservations, CLI scenario runner, replay of recorded commands, automated tests and a baseline benchmark | Someone else can replay a session locally, explain execution priority and reconcile every unit of cash and inventory. |
| **Advanced** | Multiple instruments sharing cash, durable session history, recovery, HTTP order entry, WebSocket feeds, manual trading terminal, charting, portfolio marks, seeded market makers and other agents, microstructure research and load tests | A client reconnects mid-run and reconstructs the correct book. A researcher can rerun a multi-agent session and reproduce the plots. |
| **Experimental** | Liquidity withdrawal, forced selling, flash-crash experiments, simulated communication delays, alternative allocation rules, auctions, volatility interruptions and external historical feed reconstruction where data permits | Each experiment has a baseline, treatment, repeated trials, documented assumptions and a result that could disprove the hypothesis. |

Start with fictitious symbols, one simulated currency denominated in rupees and paise, integer units, no margin, no shorting, zero fees and immediate settlement. Accounts receive explicit initial endowments. No brokerage connection, deposits, real order routing or live credentials. The simulator combines venue matching with a simplified broker and settlement model. It does not reproduce the full institutional responsibilities or regulations of either exchange.

## 2. Market microstructure through one trade

An order book stores outstanding commitments. A **bid** is an offer to buy. An **ask** is an offer to sell. Buyers prefer the lowest ask and sellers prefer the highest bid. The spread is the cost in price units of crossing from one best quote to the other while both remain available. **Depth** tells us how much can execute at each price.

[NSE's trading system description](https://www.nseindia.com/static/products-services/equity-market-trading-system) describes price priority, arrival priority within a price and trades at the passive order's price. [Nasdaq Equity 4, Rule 4757](https://listingcenter.nasdaq.com/rulebook/nasdaq/rules/nasdaq-equity-4) distinguishes displayed and non-displayed interest at equal prices. We will model one queue of fully displayed orders at each price. These sources describe public behavior. The internal data structures below are our design choices.

### Read the queue

Assume a fictional tick of ₹0.05, one unit per lot and distinct funded owners. Read each row from left to right, oldest first.

| Side | Price | Queue | Total units |
|---|---:|---|---:|
| Ask | ₹100.10 | C × 50 | 50 |
| Ask | ₹100.05 | A × 30, B × 40 | 70 |
| Bid | ₹99.95 | D × 90 | 90 |
| Bid | ₹99.90 | E × 60 | 60 |

The best bid is ₹99.95, the best ask ₹100.05. The spread is ₹0.10 or two ticks. The midpoint is ₹100.00. It is a reference value and need not be executable.

A new trader submits **buy 85 with a limit of ₹100.15**. The limit is the maximum acceptable price. Because it crosses the ask, this limit order takes liquidity immediately.

| Resting seller | Fill | Cash transferred | Buyer still wants |
|---|---:|---:|---:|
| A | 30 × ₹100.05 | ₹3,001.50 | 55 |
| B | 40 × ₹100.05 | ₹4,002.00 | 15 |
| C | 15 × ₹100.10 | ₹1,501.50 | 0 |

C keeps 35 units at the front of its queue. The best bid stays put, the spread widens to ₹0.15 and the last trade is ₹100.10. The buyer paid ₹8,505.00. The original reservation was ₹8,512.75. Release ₹7.75 of price improvement. A single incoming order generated three trades and four account changes.

- **Volume-weighted average execution price** equals Σ(price × filled units) / Σ(filled units), here ₹8,505 / 85 ≈ ₹100.058824. The average need not lie on a tick.
- **Buy slippage against the initial best ask** equals actual spend minus 85 × ₹100.05, or ₹0.75. Against the initial midpoint it costs ₹5.00. Always name the benchmark.
- **Top-level imbalance** equals (bid quantity − ask quantity) / (bid quantity + ask quantity), initially 20 / 160 = 0.125. This describes displayed liquidity. Its forecasting value is a separate research question.
- **Queue position** matters even with an unchanged quote. A buy of 30 would fill A and leave B untouched. A chart showing only ₹100.05 cannot tell B whether it traded.

### Proposed rules for ambiguous cases

| Situation | Decision |
|---|---|
| Two requests have equal timestamps | A single sequencer assigns increasing command numbers. Earlier accepted sequence wins at the same price. Client clocks have no authority. |
| A limit order stops crossing | Rest its remainder at its own limit until cancelled or session end. A partially filled resting order keeps priority. |
| A market order runs out of depth | Execute available eligible quantity and expire the remainder immediately. An empty opposite book gives zero fills and full expiry. |
| A market buy could overspend | Require a simulated cash budget within available funds. Fill only whole lots affordable at successive asks, then expire the rest. This is our protected market-buy convention. |
| A trader would match their own order | Expire the incoming remainder on first self-cross. Keep earlier valid fills and the resting order. Never skip a better quote to reach another owner. |
| Cancel races with a fill | Apply sequence order. Only the owner can cancel a live remainder. Reject late or unauthorized cancels without changing balances or the book. |
| Retry after a lost acknowledgement | Remember account and request ID for the session. Return the original result for an identical retry and reject conflicting reuse. |
| Bad price, quantity or funds | Reject before matching. No implicit rounding. At session close expire resting orders in deterministic order and release holds. |

**Checkpoint.** Reset to the table. Change the buyer's limit to ₹100.05 and keep the quantity at 85. Which orders remain, what is the new spread, and how much buyer cash remains reserved? Work it out before reading the answer at the end.

## 3. Language choice

All four languages can implement deterministic matching. Priority rules, numeric bounds and input ordering determine reproducibility. Runtime design affects the engineering effort and latency distribution.

| Language | Strength for this project | Main cost | When I would choose it |
|---|---|---|---|
| Python | Fastest way to express rules, inspect failures and explore data. Arbitrary-precision integers help with independent accounting checks. | Interpreter and object overhead make tight loops costly. A fast implementation may later require native extensions. | A teaching prototype, independent reference model and research notebooks. |
| C++ | Fine control of layout, allocation and memory locality. Rich experience with low-latency engineering transfers here. | Iterator invalidation, undefined behavior and lifetime bugs require discipline, sanitizers and extra review. | Choose if mastering modern C++ for trading infrastructure is itself the primary goal. |
| Rust | Native compilation, explicit ownership, strong enums for order states, ordered maps, checked arithmetic and integrated testing. No tracing garbage collector. | Learning ownership while designing mutable queues can slow the first weeks. An intricate linked structure increases that cost. | **Recommended for the authoritative core** given the emphasis on correctness, systems learning and later profiling. |
| Go | Straightforward builds, convenient networking, good profiling and a relatively small language. | Garbage collection and allocation patterns can affect tail latency. Ordered price indexes need an additional design or library choice. | Choose for a service-first project where rapid backend development outweighs fine control over allocation. |

No speed ranking is assumed. A simple implementation with good locality can beat a more elaborate one. A single state owner also limits how much matching benefits from language-level concurrency.

### Recommended stack, added only when needed

| Layer | Choice and reason |
|---|---|
| Core and CLI | Stable Rust, Cargo, standard collections, built-in tests. Add Serde for explicit, versioned scenario and event formats. One native Apple Silicon build. |
| Verification | Rust property testing with proptest, a small independent Python list-based model and reproducible fixtures. Exchange files first to avoid language binding complexity. |
| History | Local JSON Lines for inspectable MVP sessions. Move to SQLite transactions for crash recovery and queries when required. |
| Network | Axum and Tokio in an adapter for HTTP and WebSockets. Keep async work outside the book. |
| Terminal | TypeScript, React and Vite. Use Canvas for dense heatmaps and a chart library such as Lightweight Charts for candles after checking license and attribution. |
| Research and measurement | Python with NumPy, Polars and notebooks for offline studies. Criterion for isolated Rust benchmarks, a separate workload driver for latency distributions and macOS Instruments for profiling. |

Use native local processes. A message broker, container cluster, separate database server and Python-to-Rust bindings would introduce failure modes before we have a use for them.

## 4. Modular architecture

One process can contain several independent modules. Begin with a synchronous Rust library and a CLI. Later add an asynchronous server that submits to the same single writer.

```text
Scenario runner       Agent scheduler        HTTP gateway
         └──────────────────┬──────────────────────┘
                     Command sequencer
                            │
              Exchange session, single writer
                ├── Request identity and validation
                ├── Accounts and reservations
                ├── Instrument → order book → matching
                └── Settlement and ordered event batch
                            │
                    Session journal
                   ┌────────┴──────────┐
             Public projections    Private reports
             Depth and trades      Fills and balances
                   └────────┬──────────┘
                       CLI or WebSocket
```

### Boundaries and failure handling

1. **Domain** defines instrument specifications, IDs, tick sizes, lot sizes and allowed ranges. A command expresses intent. An event records a fact such as a trade, rejection, expiry or cancellation.
2. **Session** owns a single global command order, even across symbols. Two simultaneous buys for different instruments cannot both spend the same cash. A matching library knows nothing about sockets, files or UI.
3. **Risk and settlement** reserve buy cash or sell inventory before matching. On a fill, transfer the same cash amount from buyer to seller and the same units in reverse. Reduce holds and release excess. Remaining limit-buy hold equals remaining units × limit price. Reservations partition existing assets.
4. **Book** selects eligible counterparties and produces fills. The session finishes settlement and the associated events before processing another command. Validate bounds before mutation. Halt on an internal consistency or journal failure and recover from a verified boundary. Never continue trading on uncertain state.
5. **History** records initial balances, instrument configuration, rule version, logical times and ordered commands, including rejects. Label each resulting event by command sequence and within-command index. Replay regenerates events for comparison. Never apply both commands and their generated fills to the ledger.
6. **Projections** derive public depth and trades separately from account-specific state. Publish only completed batches. Give each public stream its own contiguous sequence so private events do not appear as missing public messages. A client loads a snapshot at sequence S and applies buffered updates from S+1. Resnapshot on gaps or overflow. A slow browser cannot block matching.
7. **Simulation** advances logical time. For simultaneous scheduled actions, use a documented stable tie-breaker, such as insertion sequence. Record generator version and seeds. Replay live sessions from captured command order because network arrival order can change between runs.

MVP replay covers complete recordings. For crash recovery, commit a command and its outcome together before acknowledging it, then test interruption at each write boundary. Snapshots can shorten recovery once measured replay time warrants them.

### Numerical contract

Store price as positive integer ticks, quantity as whole lots and balances as integer paise. Use distinct types. Convert a decimal string at the boundary and reject off-grid values. For a fixed instrument,

**cash in paise = price ticks × paise per tick × lots × units per lot.**

Use bounded 64-bit inputs and checked, wider integer intermediates such as 128-bit values. Set admissible bounds for products, totals and IDs. Four arbitrary 64-bit factors can overflow even a 128-bit result. Keep averages as numerator and denominator until presentation. Send large integer fields to browsers as decimal strings to preserve precision. Floating point is appropriate for exploratory statistics and chart coordinates. Settlement always uses exact trade amounts.

### Book design and cost

Start with two ordered maps (Rust BTreeMap), one per side. Each price maps to a FIFO deque of order IDs plus total remaining units. A hash table maps each live ID to its owner, side, price and remainder. Price ordering comes only from the trees and arrival ordering only from the deques.

Let P be active price levels on a side, Q the length of the affected queue, F the number of fills and L the number of levels visited.

| Operation | Expected cost in the proposed design |
|---|---|
| Find best price or locate a level | O(log P) upper bound for tree traversal |
| Rest an order | O(log P) plus amortized O(1) queue append and expected O(1) ID insertion |
| Match a sweep | O(L log P + F) when processing each level in one visit, assuming expected constant-time ID lookup |
| Cancel arbitrary live order | Expected O(1) ID lookup, then O(log P + Q) to locate the level and remove from its deque |
| Hold active state | O(P + N) for N live orders, excluding session history and retry records |

The ID index alone cannot unlink an order from the middle of a deque in constant time. If cancel-heavy benchmarks expose that cost, compare an arena of nodes linked by stable indices. That gives constant-time unlinking once located, with tree work for level maintenance and more invariants to test. A dense price array suits a bounded, narrow price range. A heap complicates arbitrary removal and depth traversal.

## 5. Learning roadmap and release gates

Before each major component, we will first discuss the problem, a documented venue practice or its closest analogue, the math, the data structures and costs, competing designs, and the tests. You predict a small example. We agree on expected results before implementation. Keep each Git commit focused on one reviewable rule or capability with its tests and relevant documentation. Record consequential choices and the evidence that would justify revisiting them.

Effort estimates below are planning ranges for one student learning as they go. Each gate is a proposed acceptance criterion, not a measured result.

| Phase | Study | Deliverable and exit test | Hours |
|---|---|---|---:|
| 0 · Rulebook | Continuous auctions, state transitions, ownership basics, fixed-point arithmetic | Agree on at least 12 hand-worked scenarios covering both sides, invalid inputs, queue priority, sweeps, cancels and funds. Predict exact ordered outcomes. | 6–10 |
| 1 · Book | Rust enums and borrowing, FIFO, ordered maps, asymptotic analysis | Single instrument in memory. Pass applicable phase 0 fixtures plus mirrored buy/sell cases. Check priority and book invariants after every command. | 20–35 |
| 2 · Accounts | Double-entry reasoning, encumbrances, atomic transitions, overflow | Reconcile every fill, hold and release. Pass budget exhaustion, self-cross, insufficient funds, duplicate request and late cancel cases. | 15–25 |
| 3 · Reproducible MVP | Serialization, canonical ordering, property tests, differential testing, latency percentiles | CLI replays 100 seeded runs × 1,000 commands with identical events and final state. Compare against the reference model. Publish a local baseline and a clean-start guide. | 20–35 |
| 4 · Multiple instruments and recovery | Shared collateral, transactions, idempotency, fault injection | Trade three symbols with shared cash. Race buys against one balance. After forced restarts, recover every committed command exactly once in state. | 20–35 |
| 5 · Live gateway | Backpressure, async I/O, snapshots, sequence gaps, account isolation | Two clients submit and watch orders. Drop updates, reconnect and compare reconstructed depth with an authoritative snapshot. Verify account isolation. | 20–35 |
| 6 · Trading terminal | Reactive state, chart sampling, OHLCV aggregation, inventory marking | Order ticket, cancel action, positions, live ladder, tape, depth curve, candles and heatmap. Reconcile one recorded session against independent calculations and test stale-feed indicators. | 35–65 |
| 7 · Agent laboratory | Discrete-event simulation, stochastic arrivals, inventory risk, adverse selection, experimental controls | Run funded noise traders, a market maker and a directional trader. Reproduce a seeded session. Compare inventory-aware and symmetric quoting over at least 30 paired seeds. | 30–55 |
| 8 · Stress and optimization | Market impact, drawdown, resiliency, confidence intervals, cache locality | Run a controlled liquidity shock, report uncertainty and profile a bottleneck. Retain an optimization only if replay agrees and repeat measurements improve the target metric. | 30–60+ |

### How the advanced features become research tools

**Terminal.** A candle uses first, maximum, minimum and last trade prices over a half-open time interval, with summed executed volume. An interval without trades is empty unless explicitly marked as carried forward. A heatmap samples outstanding quantities by price and logical time, including cancels. A trade tape alone cannot reconstruct that history. Show a missing mark when a two-sided midpoint is unavailable. Report the fraction of time the book is one-sided alongside spread statistics.

**Market maker.** Begin with a two-sided quote around an observable reference price. As inventory rises above target, shift the quote center down to discourage more purchases and encourage sales. Specify tick rounding, size limits, starting inventory and a startup reference when the book is empty. Agents submit ordinary orders with the same constraints as everyone else. Track realized fills, inventory, marked equity and price movement after a fill. A profitable-looking spread can disappear if prices consistently move against the maker after execution.

**First experiment.** Does withdrawing half the market makers amplify the impact of a fixed sell program? Use matched starting states and the same exogenous order schedules. In treatment runs, selected makers cancel their quotes and stop quoting for a fixed interval. In controls they continue. Record depth within five ticks of the pre-shock midpoint, volume filled, sell slippage, maximum drawdown and time to regain 90% of baseline depth. Count runs that never recover. Report paired differences and uncertainty. A flash crash is a possible observation. Never draw a predetermined price path and claim it emerged from matching.

**Historical replay.** Own-session replay is exact under a pinned rule version. Reconstructing a real historical book requires appropriately licensed event data with sufficient detail and gap handling. Candles cannot recover FIFO priority. Inserting a hypothetical order changes available liquidity, so later historical events may become inconsistent. Treat counterfactual simulation as a separate model.

## 6. Verification and benchmarking

### Correctness comes first

| Layer | What would catch a defect? |
|---|---|
| Hand-calculated fixtures | Compare the full ordered fill list, IDs, prices, remaining queues, balances and rejection reasons. Include empty books, one-lot boundaries, multiple makers at one price, deep sweeps and overflow. |
| Invariants after each command | Best bid is strictly below best ask when both exist. Every live order appears exactly once. Quantities are positive, level totals equal their queues and priority is preserved. |
| Order accounting | For every accepted order, original quantity equals filled + live + cancelled + expired. Both counterparties agree on price and quantity. No trade breaches either limit. |
| Ledger accounting | Available and held assets are nonnegative. Holds reconcile to live commitments. Total cash and each instrument's total inventory remain equal to their starting totals in this closed, fee-free model. Rejects leave financial and book state unchanged. |
| Independent oracle | Python scans a flat list for the best eligible order by price and sequence. Compare each command's output and normalized state against Rust. Shrink failures to a minimal trace and keep it as a regression test. |
| Recovery and delivery | Replay identical input after restart. Sort unordered collections for comparison. Test duplicate messages, gaps, slow clients, corrupted journal tails and failures between commit and acknowledgement. |

Run fast fixtures and short generated sequences on every change. Run long seeded campaigns and recovery tests before milestones. Failed seeds belong in the test suite. A final-state match alone can hide trades allocated to the wrong queue owner.

### Benchmark protocol

1. **Separate the measurements.** Measure in-memory matching, full session processing with risk and settlement, persistence-enabled handling, then local client-to-acknowledgement and client-to-visible-update latency. Report the durability policy. Time with a monotonic clock outside the deterministic state.
2. **Control the inputs.** Pre-generate valid, funded traces. Start with a mixed workload of 50% resting submissions, 30% live cancels and 20% marketable orders. Add a long single-price queue, multi-level sweeps, bursts and a separate invalid-request workload. Record achieved mix, fills and book sizes. An empty book can make throughput misleading.
3. **Establish a baseline.** Use native ARM64 release builds on the Mac. Warm up, run five repetitions of at least 100,000 measured commands per workload and retain raw samples. Record chip, memory, macOS, toolchain, Git revision, seed, power mode and background load. Check timing overhead for tiny operations.
4. **Report distributions.** Publish commands/s, trades/s, p50, p95, p99, maximum latency, memory and queue depth. Report variation across runs. At 100,000 samples only about 100 observations populate the slowest 0.1%, so treat deeper tail estimates cautiously.
5. **Find saturation.** Drive requests on a schedule independent of responses. Increase offered load and measure delay from intended arrival, including time queued. Report rejected and dropped requests. A client that waits for each reply can hide stalls. Set performance targets after finding the baseline and the intended simulation load.

## 7. Feasibility and risks

The proposed MVP totals **61–105 focused hours**, roughly 8–14 weeks at eight hours a week. Through phase 7 the estimate is **166–295 hours**, roughly 21–37 weeks at that pace. Rust fluency, exams, UI polish and debugging can move these substantially. Experimental research is open-ended. If time gets tight, protect the MVP and cut live UI scope first.

| Risk | Early warning | Response |
|---|---|---|
| Inconsistent funds | A cancel frees too much or two symbols reserve the same money | Keep one writer, reconcile every command and test partial fills followed by cancellation. |
| Hidden nondeterminism | A seeded run diverges after a restart | Compare the first differing event. Check wall clocks, hash iteration, random streams and scheduling ties. |
| Scope creep | More time spent on services than on explaining one trade | Gate the server and terminal on the replayable CLI. |
| Misleading research | One profitable seed, disappearing quotes or implausible fills | Track missing data and failed executions, run controls and test sensitivity to assumptions. |
| Premature optimization | A complex queue improves a microbenchmark but breaks priority | Keep the simple model as an oracle. Require workload evidence before adding complexity. |

A student can build a convincing, inspectable exchange simulator on a laptop. Production venue resilience, regulatory compliance, colocated latency and empirical validation of real market behavior are separate undertakings. The strongest portfolio demonstration will be a reproducible experiment where you can explain every anomalous fill.

---

**Checkpoint answer.** A and B sell 70 in total. C keeps all 50 at ₹100.10. The buyer rests 15 at ₹100.05 ahead of D and E by price. The spread is now ₹0.05. Cash spent is ₹7,003.50 and the remaining hold is ₹1,500.75. The same incoming limit order acted first as a taker and then as a maker.

**Phase 4 update.** The local [multi-instrument simulator](README.md) now supports shared cash, separate inventories, FIFO P&L, session recording and recovery. See [measured performance](benchmarks/README.md) and [milestone evidence](ROADMAP.md). The Phase 4 build ended at the CLI boundary.

**Phase 5 update.** The [loopback gateway](gateway/API.md) serves two authenticated simulated traders through one sequencer. See the [quick start](RUNBOOK.md#phase-5-quick-start) and [HTTP and WebSocket measurements](benchmarks/README.md#phase-5-loopback-gateway). Terminal development and autonomous trading remain future work.

**Phase 6 update.** The [local trading terminal](RUNBOOK.md#phase-6--trading-terminal) uses execution-count bars and observed depth. See [verification and limits](ROADMAP.md#phase-6--trading-terminal--19-december-2026).

**Phase 7 update.** The [agent lab](RUNBOOK.md#phase-7--agent-laboratory) now supports bounded seeded experiments and manual trading. See the [paired maker study](benchmarks/README.md#phase-7--agent-laboratory). Phase 8 remains pending.

**Phase 8 update.** The [crisis laboratory](RUNBOOK.md#phase-8--market-crisis-laboratory) runs independent pairs of simulated venues. [Research methods and raw data](research/README.md) cover withdrawal, breaker and inventory sensitivity studies. Implementation stops here for a separate release audit.
