# EXCHANGE · Engineering interview guide

## Explain one transaction first

A browser sends an authenticated order with a client-generated ID. Axum parses decimal strings, derives the trader from the token and puts work on a bounded channel. The writer checks for a repeated intent. A fresh command advances a global sequence, reserves resources and crosses the selected instrument's opposite book in a private candidate. Each execution transfers assets, spends reserved funds and updates acquisition lots. Successful reconciliation permits a state swap. In durable mode a synced record precedes the response. A subscriber receives market changes plus its own account projection. On a gap the browser rebuilds from a snapshot and a bounded prefix of the public tape.

Use the following trace to test that explanation. Each lot of ALPHA at one tick is worth five paise.

```text
CREATE 1 10000
CREATE 2 0 ALPHA 2 490
CREATE 3 0 ALPHA 2 495
START
LIMIT ALPHA 2 SELL 2 498
LIMIT ALPHA 3 SELL 2 498
LIMIT ALPHA 1 BUY 3 500
ACCOUNT 1
ACCOUNT 2
ACCOUNT 3
CANCEL ALPHA 3 2
```

Run `cargo run --locked -- --multi` and paste the lines. Predict both fills before inspecting the output. Trader 1 reserves 7,500 paise and pays 7,470. The 30-paise refund leaves 2,530 available. Trader 2 realizes 80 paise and trader 3 realizes 15. Trader 3 has one remaining unit held until cancellation. Total cash remains 10,000 and inventory remains four. The last mark is 498 ticks. Portfolio value can move when the mark changes even though cash and units are conserved.

## Guided code reading

| Pass | Read in order | Exercise |
|---|---|---|
| 1 | [Command types and matcher](src/lib.rs) → [acceptance cases](tests/acceptance.rs) | Draw two queues before and after each command. Locate the exact line where a partial maker keeps priority. |
| 2 | [Ledger](src/accounts.rs) → [transactions](src/funded.rs) → [multi-asset coordinator](src/multi.rs) | Track available, held and total balances separately. Add a BETA bid exceeding remaining cash. Predict which sequence changes. |
| 3 | [CLI](src/main.rs) → [journal](src/journal.rs) → [recovery tests](tests/replay.py) | Record the example and replay it. Explain why a complete corrupt record stops recovery. |
| 4 | [Routes](gateway/src/main.rs) → [protocol](gateway/src/protocol.rs) → [writer](gateway/src/worker.rs) → [session](gateway/src/session.rs) | Draw the timeline from admission to acknowledgement. Mark where disconnecting no longer cancels admitted work. |
| 5 | [Stream](gateway/src/stream.rs) → [feed](terminal/feed.ts) → [model](terminal/model.ts) → [desk](terminal/main.tsx) | Explain why a snapshot at sequence 90 can be backfilled while sequence 91 arrives. |
| 6 | [Scheduler](gateway/src/agents/mod.rs) → [signals](gateway/src/agents/strategy.rs) → [scenarios](gateway/src/agents/crisis.rs) | Trace one forced sale. List each random draw and identify which book state the agent could observe. |
| 7 | [Reduction](terminal/research.ts) → [Python audit](research/audit.py) → [release check](research/check_release.py) | Calculate a drawdown, slippage and censored recovery by hand. Compare your answer with the test in [calculations.mjs](terminal/calculations.mjs). |
| 8 | [Measurement harness](examples/bench.rs) → [benchmarks](benchmarks/README.md) → [studies](research/README.md) | Find the timer boundary and one confounder for each performance claim. |

## Thirty interview questions

### Matching and settlement

**1. Why use separate ordered maps for bids and asks?**

A BTreeMap keeps prices sorted. The matcher takes the highest bid or lowest ask without sorting all live orders. Integer keys give a total order. A dense price array can be faster for a small fixed price range but wastes memory over sparse prices.

**2. What is the cost of matching?**

For L occupied levels, inserting or locating a level costs O(log L). FIFO front removal and tail append are amortized O(1). This implementation reacquires the best entry on each fill, so a sweep of F makers has an O((F+1) log(L+1)) tree-work bound, plus output and expected hash work. Debug assertions scan the book. Funded processing also copies and reconciles state.

**3. Why is cancellation not constant time?**

A hash index maps ID to side and price. The engine looks up that level, finds the order in its queue, checks ownership and removes it in order. For Q orders there this costs O(log L + Q) expected. Stable handles could accelerate removal at the price of a more complex storage and lifetime model.

**4. Why execute at the maker price?**

The resting order supplies a firm price. A buyer willing to pay 500 crossing an ask at 498 trades at 498. A sweep may execute at multiple prices. The buyer's limit constrains every match.

**5. How do insufficient liquidity and self-trading differ?**

Missing depth leaves a market remainder expired. A non-crossing limit remainder rests. If the next maker belongs to the taker, the incoming remainder expires even for a limit. Earlier fills stand. Skipping that maker would change priority.

**6. How does a budgeted buy work?**

Reserve the positive budget upfront. At price p and tick value τ, affordable lots are floor(remaining budget / (pτ)). Fill the minimum of this, maker lots and remaining demand. Refund unused money on exit. A valid order can execute nothing.

**7. Why separate available and held balances?**

A live bid makes some cash unavailable to later bids on any asset. A live ask locks only units of that symbol. Available plus held gives ownership. Reserving twice against the same cash is impossible when the next command sees the previous commitment.

**8. What exactly is conserved?**

After account creation closes, total cash and each asset's units are independently fixed. Rebuild expected holds from all live orders. Each account also satisfies cash plus open acquisition cost minus opening book value equals realized P&L. Market value is a different quantity.

**9. How is FIFO P&L computed?**

Consume the oldest acquisition lot first. Buying two units at 100 paise and one at 120 then selling two at 130 realizes 60. The last unit has cost 120 and unrealized gain 10 at a 130 mark. A positive unmarked position has unknown unrealized P&L.

**10. What does atomic rejection mean here?**

A failed candidate is discarded with all tentative fills, reservations and history. The outer trading sequence can still advance. A partial execution with an expired remainder is a valid result. The injected missing-counterparty test in funded.rs exercises rollback after an earlier fill.

### Rust and persistence

**11. Why use nonzero types and wide integers?**

NonZeroU32 prices and lots exclude zero at the boundary. Trader IDs are nonzero u64. Cash and commitments use u128, realized gains use i128. Widen before multiplying. A single fill is bounded by 10 × (2³²−1)² paise. Opening cash and units are capped and cumulative results use checked operations.

**12. What does borrowing accomplish in the matcher?**

An exclusive reference to the exchange allows separate mutable borrows of its two side maps. A short-lived mutable borrow of the front order ends before the queue is popped. The compiler guards aliasing. Tests must still enforce economic rules.

**13. Where does ownership simplify concurrency?**

The writer owns the live session. Other tasks move jobs into a channel and receive owned results through one-shot replies. There is no interval in which another writer can spend a provisional balance.

**14. Why clone the session?**

Cloning gives a clear commit boundary and simple rollback. Cost grows with accounts, lots, live orders and histories. A write set or undo log could touch less data. Validate any replacement against the same reference model, failed sweeps and replay traces.

**15. What does the journal guarantee?**

A versioned header selects the adapter. Rows contain sequence, preceding fingerprint, canonical state fingerprint, input, result and checksum. The writer syncs before acknowledging. Recovery re-executes and compares outcomes. Sync depends on filesystem and hardware guarantees.

**16. Can replay detect every failure?**

No. Recovery can discard an incomplete trailing row on resume and rejects divergent complete records. A missing whole suffix cannot be detected without an external trusted end marker. FNV fingerprints do not authenticate hostile modifications. A lost acknowledgement can follow a durable commit.

### Gateway and terminal

**17. What determines ordering between simultaneous clients?**

The accepted queue order and writer scheduling determine the live order. Replaying that order is deterministic. Reissuing concurrent HTTP calls can produce another interleaving. Logical agent experiments isolate both arms from manual traffic.

**18. What does idempotency guarantee?**

A repeated trader and request ID with the same normalized intent returns the stored receipt. Different content conflicts. Once admitted, a disconnected caller can still have a committed trade. Retry the same request in the same session. Durable startup reconstructs the cache, while a fresh memory session forgets it.

**19. Where is backpressure applied?**

Main queue capacity is 128 jobs, with nonblocking admission. Each human feed retains 64 events. Lag invokes gap recovery. The browser caps pending message work at 512 and reconnects if overwhelmed. One research slot per token accepts one block at a time. These limits do not cap all connections or lifetime history.

**20. How is a snapshot race avoided?**

The writer constructs its snapshot and subscribes within one job. No command can interleave. The client backfills only the recorded trade count and applies consecutive deltas in order. Absolute level sizes replace old values and zero deletes a level.

**21. What is the authentication boundary?**

The HTTP bearer token determines the trader, and the socket authenticates in its first message. Public trades carry order IDs. Balances and open orders are private projections. Both tokens can control the shared simulation. The workstation holds both secrets for switching, which assumes a trusted local operator.

**22. Why keep prices as strings in JSON?**

JavaScript Number cannot represent every integer above 2⁵³−1. Decimal strings round-trip through BigInt. Charts receive numeric projections. VWAP is Σpq / Σq, with rounding only at display. Undefined VWAP stays missing when volume is zero.

### Simulation, statistics and measurement

**23. How does market making manage inventory?**

Take a midpoint or last-price fallback. Shift the center by minus trunc(skew × (inventory−40)/10), then quote a half-width on both sides. A long maker lowers its bid and ask. This encourages sales but may sacrifice spread or cross the book.

**24. What separates momentum from mean reversion?**

Momentum compares latest and oldest prints in a full window. Reversion trades against a sufficiently large standardized displacement. With W prices, sum S and sum of squares Q, variance is (WQ−S²)/W². A squared integer comparison avoids floating decision noise. Flat windows have no valid z-score.

**25. What drives the other strategies?**

Noise traders randomize side and aggressiveness. Fundamental traders compare a private biased synthetic value with the latest mark and limit their execution price. Takers submit market orders with configurable buy probability. Every strategy faces the same risk checks.

**26. How do you prevent look-ahead?**

The strategy receives public quotes, past fills, its holdings and its random stream. Interventions observe only current or earlier marks. The scheduler advances one logical decision at a time. Outcomes such as recovery are calculated after observation and never supplied as trading signals.

**27. What makes the breaker study paired?**

Both arms receive flash-selling pressure from aligned draws. Only one blocks new ALPHA orders after a threshold breach. The model consumes normal strategy draws even when replacing or blocking actions. Resulting order books can differ. Reopening preserves surviving orders without an auction.

**28. How could the last price hide a crisis?**

Without bids an aggressive sale may expire without a print. Inspect available quotes and displayed depth alongside prices. Spread is only defined with both sides. Slippage uses executed volume against the pre-order opposite touch, so unfilled demand is invisible to it.

**29. How should recovery and uncertainty be reported?**

Confirm a shock decline and then a recovery-period trade at or above the baseline close. Censored paths have missing recovery time. Restricted waits cap follow-up at 600 turns. Resample paired seed differences 10,000 times. The mean breaker wait difference was −102.63 turns and median −7.50, a reason to examine the distribution.

**30. What can the benchmarks establish?**

They isolate specific workloads. The empty clock control is comparable to matching latency. HTTP tests use serial requests, and durable latency includes file sync. For a capacity study, vary arrival rate independently of acknowledgements and measure queue delay, tail latency, rejections and memory at fixed book shapes.

## A useful closing exercise

Choose one result you would challenge. For example, lower maximum drawdown under a breaker can coexist with fewer trading opportunities. State the mechanism, identify the measurement boundary, point to the raw data and propose a test that could contradict your interpretation. That is a stronger demonstration of understanding than memorizing a throughput figure.
