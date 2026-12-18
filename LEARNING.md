# Exchange learning journal

## Phase 0 · How does an order become a trade?

Our first task is to predict the exchange's response with pencil and paper. The [roadmap](ROADMAP.md) turns these predictions into tests. The [blueprint](PROJECT_PLAN.md) covers the longer project. The rules here take precedence for the first single-instrument milestones.

### 1. Think in commitments

A seller offers 4 units at ₹100.00. Another seller offers 3 at ₹100.00. A buyer is willing to pay up to ₹100.10 for 5 units. Should the first seller receive ₹100.10? Should the two sellers share the fill in proportion to their sizes?

The answer depends on the venue. [NSE's trading system](https://www.nseindia.com/static/products-services/equity-market-trading-system) describes price priority, time priority within a price and execution at the resting order's price. [Nasdaq Equity 4, Rule 4757](https://listingcenter.nasdaq.com/rulebook/nasdaq/rules/nasdaq-equity-4) also distinguishes displayed and non-displayed liquidity. We adopt one fully displayed queue per price and execute at the resting price. Our first seller sells 4 units in one trade. The second sells 1 unit in another. Both get ₹100.00 per unit.

Call the waiting seller the **maker** and the incoming buyer the **taker**. A limit specifies a boundary. It does not guarantee that the order will wait. A partially filled limit can take liquidity now and supply it later.

### 2. Write the rulebook before the loop

These are local simulation policies, including our specific choices for self-trade prevention and protected buys. Only the milestones listed in [ROADMAP.md](ROADMAP.md) will activate them. All assets are simulated.

| Decision | Exact behavior |
|---|---|
| Instrument | One fictional symbol SIM. One lot is one unit. One tick is 5 paise. Enter positive whole ticks and lots only. No decimal conversion in the first CLI. |
| Order of arrival | One synchronous writer processes one command to completion before the next. Each nonblank input line consumes the next sequence starting at 1, including rejects and cancels. Blank lines do nothing. No timestamps or user-supplied order IDs. |
| Identity | An accepted new order's ID equals its command sequence. Trader ID is a positive integer supplied by the local scenario. It identifies common ownership for tests and provides no authentication. Repeating a line is a new command. Network retry protection comes later. |
| Priority | Highest bid first, lowest ask first. At one price take the oldest live order first. A partially filled maker stays at the front with its original ID. |
| Eligibility | A buy limit crosses if best ask ≤ limit. A sell limit crosses if best bid ≥ limit. Equality trades. Stop before examining ownership if the quote does not cross. Execute each trade at the maker's price. |
| Limit remainder | Append it to the back of its own price queue. It stays until filled, cancelled or session end. No order amendments. The first CLI prints final state at end of input before discarding the in-memory session. |
| Market remainder | No price limit and no resting. Sweep eligible levels until filled or stopped. Expire any remainder immediately, including the full amount on an empty book. Expiry is an accepted outcome. |
| Market buy | Require a positive paise budget. Cap each fill by floor(remaining budget / maker price in paise). Subtract exact spend. If unable to afford one more unit at a displayed ask, expire with Budget. A market sell takes quantity only. |
| Self-trading | On reaching an otherwise eligible maker with the incoming trader's ID, expire the incoming remainder with SelfTrade. Preserve earlier fills and the maker's position. Never skip to a worse or later quote. |
| Stop precedence | Finish if quantity is zero. Otherwise check empty book, limit eligibility, self-trade, then affordability. Empty book means rest a limit or expire a market order with NoLiquidity. Thus simultaneous empty depth and exhausted budget give NoLiquidity. |
| Cancel | The owner can cancel the entire live remainder by ID. Remove an empty price level. A missing, filled, expired or already cancelled order gives UnknownOrder. A live order owned by someone else gives NotOwner. A cancel cannot reverse a trade. |
| Money | Phase 1 assumes inventory and funds are available except for the explicit market-buy cap. Phase 2 reserves limit buys at their limit, market buys at their stated budget and sells against inventory. Reject insufficient available assets before matching. No borrowing, shorting or fees. |

**Why single-threaded?** If a cancel and a crossing buy arrive together, either outcome may be reasonable. Sequence decides which happens here. A cancel first removes the sell. A buy first can fill it, causing the cancel to fail. Replaying the same input must always select the same outcome. We can introduce concurrent network readers later without giving them permission to mutate the book.

### 3. Work through an example in integer ticks

At 5 paise per tick, ₹100.00 is 2,000 ticks. A limit of 2,002 ticks is ₹100.10. Write the queue head on the left.

| Sequence | Command | Ordered trades | Book after the command |
|---|---|---|---|
| 1 | Seller 11 offers 4 at 2000 | None | Asks 2000 → [#1 × 4] |
| 2 | Seller 22 offers 3 at 2000 | None | Asks 2000 → [#1 × 4, #2 × 3] |
| 3 | Buyer 33 wants 5 at 2002 | #1 sells 4, then #2 sells 1, both at 2000 | Asks 2000 → [#2 × 2] |
| 4 | Buyer 44 wants 3 at 2001 | #2 sells 2 at 2000 | Bids 2001 → [#4 × 1] |

For each pair, the fill is **min(incoming remaining, maker remaining)**. Subtract that same amount from each. At least one order finishes, so the loop makes progress. A budget-limited fill can also leave both orders live temporarily, but the next check then finds less than one unit affordable.

Order #3 spent 5 × 2000 × 5 = 50,000 paise or ₹500.00. Its maximum commitment was ₹500.50. A future account ledger will release the ₹0.50 difference. Order #4 is both a taker and a maker. Its final bid is at its own limit, 2001.

**Conservation check.** Seven units were offered, eight demanded and seven traded. The single unit left on the bid reconciles both sides. Count each trade once for market volume, even though two orders report a fill.

**Market-order variation.** Reset after sequence 2. A market buy for 9 with a 55,000-paise budget buys 4 then 1. The last 5,000 paise cannot buy another unit. Expire 4 with Budget. With 90,000 paise the same order buys all 7 and expires 2 with NoLiquidity.

### 4. How the algorithm finds the next order

Imagine searching all resting sells for the smallest pair (price, sequence). Compare price first, then sequence only on a tie. For bids prefer larger prices, then smaller sequence. This is the simple Python model. Scanning N orders costs O(N) per selection. It makes an excellent independent check because it has no price queues to maintain.

For Rust, maintain two BTreeMaps from price to VecDeque of resting orders. The lowest ask is the first ask key, the highest bid the last bid key. A deque allows appending at the back and removing from the front without shifting the whole queue. Start with complete orders inside the queues. Add a live ID → side and price index only when cancellations arrive. A heap makes ordered depth inspection harder. Pro-rata allocation would require a rounding policy and produce different fills.

1. Look up the best opposite price. Apply the stop rules above.
2. Inspect only the head of that price's queue. Compute the executable quantity.
3. Emit one trade for that pair. Reduce both remainders. Remove a depleted head and prune an empty level.
4. Repeat until finished or stopped. Emit the final disposition of the incoming order.

For P levels, a tree lookup costs O(log P) and a deque push is amortized O(1). Looking up the level again on every fill gives a simple O((F + 1) log(P + 1)) bound for F fills, plus reporting. Processing each visited level in one pass can reduce that to O(L log(P + 1) + F) over L visited levels plus a final lookup. A full diagnostic snapshot separately costs O(N). A cancellation index still leaves O(Q) work to remove an arbitrary order from a queue of length Q. Measure before replacing the deque.

**Why the book stays uncrossed.** Assume the old best bid is below the old best ask whenever both exist. Matching only removes opposite liquidity. A new bid rests only if the remaining best ask is higher or absent. The symmetric argument holds for asks. Self-crosses expire the incoming remainder. This proves the invariant by induction from an empty book.

### 5. Numerical safety

Floating-point arithmetic can introduce representational error for decimal amounts. Store exchange prices as ticks and monetary transfers as paise. An average price can be a fraction of a tick. Keep its exact numerator and denominator until display.

- Trader IDs, sequences and order IDs use positive u64 values. Price and order quantity are restricted to 1 through 4,294,967,295 (u32 maximum). Budgets are positive u128 paise. Only ASCII unsigned decimal digits are valid for numbers.
- Parse with range checks. Wrong command shape or side gives Syntax. Validate fields left to right. Nondigits give InvalidInteger, excessive magnitude gives OutOfRange and zero gives ZeroValue. Reject without a trade or book mutation. Only the sequence advances.
- Widen before arithmetic. One order costs at most 5 × (2³² − 1)² paise, below 2⁶⁷. Even a full session's live quantity is below 2⁹⁶ because there are fewer than 2⁶⁴ orders. Use checked u128 operations for these quantities. Avoid unbounded session turnover counters. Compare affordability in the wider type before narrowing a capped fill.
- When sequence 2⁶⁴ − 1 has been used, stop before accepting another command with SequenceExhausted. Never wrap, saturate or reuse IDs. Any unexpected internal arithmetic failure halts the session without publishing the incomplete batch. Discard that session and reproduce the fault from the input prefix. Future balance checks must cover all transfers before committing changes.

### 6. Rust for someone who already programs

Think of Cargo as the build tool, dependency manager and test runner. A package can contain a reusable library and a small executable. The executable will parse lines and print outcomes. The library will know only trading types and rules. After approval, the first development loop will be cargo test, cargo run, then cargo test --release to check the same behavior under optimization.

| Rust concept | What it means here |
|---|---|
| let and mut | Bindings are immutable by default. The order's original size stays fixed. Its remaining size changes. |
| struct and newtype | A struct groups related fields. Wrapping raw integers in distinct PriceTicks and Lots types makes accidentally adding a price to a quantity a type error. |
| enum and match | Side is Buy or Sell. Matching exhaustively forces both cases to be considered. Later, separate limit and market variants can carry only the fields valid for each. |
| Ownership and moves | A non-Copy order moved into a queue belongs to the queue. The previous binding cannot keep changing it. Small values like a u32 are copied by value. |
| Shared borrow, &Book | Read book state without taking ownership. Many readers may share that borrow. |
| Exclusive borrow, &mut Book | Temporarily give one operation exclusive access to change the book. Shared and exclusive borrows of the same data cannot overlap in use. |
| Option | An empty book gives None for best ask. Some(price) means a quote exists. No sentinel price is needed. |
| Result | A bad request is an expected error with a reason. A valid order with zero fills is a successful outcome. |
| Checked arithmetic | checked_add returns an Option. The absence of a representable sum becomes a decision we must handle explicitly. |

**First borrow-checker intuition.** Suppose you hold a mutable reference to the head order. Removing its entire price level would invalidate that reference. Read the fields needed for the trade, update the head, finish using that borrow, then remove the empty level. Rust checks this at compile time. It cannot check that the correct trader got the fill. That requires our acceptance cases.

For a short reading sequence use [the Rust Book's ownership chapter](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html), [borrowing](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html), [enums](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html) and [pattern matching](https://doc.rust-lang.org/book/ch06-02-match.html).

### 7. Predict before running

Return to the book after command 2. Trader 22 now submits a buy for 6 at 2002. Which trade happens before self-trade prevention? How much expires? What order keeps its place? Then change the buy limit to 1999. Does ownership matter?

<details>
<summary>Check your reasoning</summary>

Trader 22 buys 4 from trader 11 at 2000. Its incoming 2 expire with SelfTrade. Its original sell of 3 remains unchanged at the front. At 1999 the price does not cross, so all 6 rest as a bid. Opposite orders from one trader may coexist at noncrossing prices.

</details>
