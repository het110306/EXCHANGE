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

## Phase 1A · From command to queue

### Run it

From the repository root, load the existing Rust environment and replay the demo.

```sh
source "$HOME/.cargo/env"
cargo run --offline --locked --quiet < examples/demo.txt
```

For an interactive session, run `cargo run --offline --locked --quiet` without the file. The terminal waits quietly for input. Type one order and press Return. Use Control-D on a new line to exit. Each run starts empty. Type only commands, without prompts or comments.

The fields are `LIMIT trader_id BUY|SELL lots price_ticks`. One tick equals 5 simulated paise. In `ASKS 2000[#1:T11x4,#2:T22x3]`, the ask is ₹100.00. Trader 11's order #1 has four lots ahead of trader 22's three. A dash means no orders on that side.

The third command of [the demo](examples/demo.txt) prints this exact report.

```text
SIM #3
TRADE maker=1 taker=3 lots=4 ticks=2000
TRADE maker=2 taker=3 lots=1 ticks=2000
Filled
BIDS -
ASKS 2000[#2:T22x2]
```

**Filled refers to #3.** Maker #2 still has two lots. The final command #4 buys those two and becomes the only bid for one lot at 2001.

### Read the Rust implementation in execution order

1. [The CLI](src/main.rs) splits a line into five fields. A slice pattern checks the command shape. The generic function `positive<T: FromStr>` lets the field's destination type select the numeric range. `?` returns a validation error early. Blank lines never reach the sequencer.
2. [The library](src/lib.rs) accepts a `Result<LimitOrder, Rejection>`. Both variants consume one sequence. `checked_add` produces `None` at the end of the ID range, so the session stops before mutation. Only a valid order enters `match_limit`. A rejected command cannot modify either queue.
3. `Lots` and `PriceTicks` wrap nonzero integers. These distinct types prevent accidentally swapping the price and quantity on input. The compiler derives `Ord` for prices, allowing them to be tree keys. The mutable remainder uses a plain u32 because matching can reduce it to zero.
4. Rust permits separate mutable borrows of the bid and ask maps because they are different fields. A single `match` assigns them the roles of same and opposite side. A buy takes the first ask entry. A sell takes the last bid entry. Each occupied entry gives access to its price and FIFO queue.
5. `front_mut()` borrows the actual maker. The engine copies its ID into the trade, reduces both quantities by their minimum and finishes using that borrow. It can then pop a depleted maker and remove an empty level. A partially filled maker never leaves its queue. This is why no sorting is necessary to preserve its place.
6. If lots remain after a price stop, `entry(...).or_default().push_back(incoming)` creates the queue if needed and moves the order into it. The CLI borrows the final book read-only to print both sides and flushes once per command.

Each iteration either ends matching or consumes at least one of the two orders. The implementation looks up the best level on every fill. For F fills and P active levels, the tree work is O((F + 1) log(P + 1)) for a nonempty book, plus amortized constant work per fill. Scanning and printing N resting orders adds O(N) work. The CLI is a diagnostic view, so its elapsed time says little about matching latency alone.

### How we know the result is right

[The Python model](tests/reference.py) scans a list for the most competitive eligible order every time. For an incoming sell, minimizing the pair (−bid price, order ID) picks the highest bid and then the oldest order. For an incoming buy, minimize (ask price, order ID). Python uses signed arbitrary-precision integers here. The Rust matcher never negates an unsigned price.

[The verifier](tests/verify.py) checks Rust output against Python, the hand-worked cases and repeated runs. It reconstructs each order's quantity from the trade lines and snapshots. For order #2 in the demo after #3, original 3 = filled 1 + live 2 + expired 0. After #4, original 3 = filled 3 + live 0 + expired 0.

These are **order book invariants**. We can detect lost lots or invalid prices. **Financial conservation** requires tracking each trader's cash and holdings before and after settlement. Those balances do not exist in 1A. For the exact commands and test counts see [the verification record](ROADMAP.md#verification-record--18-december-2026).

### Five experiments

Start a fresh CLI for each block. Predict the final book before entering its last command.

#### 1. Can a later order jump the queue?

```text
LIMIT 1 SELL 4 2002
LIMIT 2 SELL 1 2000
LIMIT 3 BUY 3 2005
```

Order #2 sells first despite arriving later. Then #1 sells two and keeps two. The buyer pays the makers' prices of 2000 and 2002 ticks.

#### 2. Does a partial fill lose priority?

```text
LIMIT 1 BUY 5 2000
LIMIT 2 BUY 4 2000
LIMIT 3 SELL 3 2000
LIMIT 4 SELL 3 2000
```

Order #4 sells two to #1 before selling one to #2. Only #2 remains with three.

#### 3. From taker to maker

```text
LIMIT 1 SELL 2 2000
LIMIT 2 SELL 3 2002
LIMIT 3 BUY 5 2001
LIMIT 4 SELL 1 1999
```

Order #3 takes two at 2000 and posts three at 2001. It then buys one as the maker at 2001. The spread ends at one tick.

#### 4. A self-cross in the middle of a sweep

```text
LIMIT 1 SELL 2 2000
LIMIT 2 SELL 3 2001
LIMIT 3 SELL 5 2002
LIMIT 2 BUY 7 2005
```

Two trade at 2000. The remaining five expire at trader 2's own ask. Both later asks survive.

#### 5. Can a bad order steal priority?

```text
LIMIT 1 BUY 2 2000
LIMIT 2 BUY 0 2001
LIMIT 3 BUY 2 2000
LIMIT 4 SELL 3 1999
```

Sequence #2 is rejected. The sell fills #1 for two and #3 for one. The surviving bid is #3 for one. The gap in IDs is deliberate.

## Phase 1B · Remove a live remainder

Use `CANCEL trader_id order_id`. A successful `Cancelled(3, 1)` removes one remaining lot from order #3. The cancellation consumes its own sequence. A different trader gets NotOwner, and an ID with no live remainder gives UnknownOrder.

The Rust HashMap points from ID to side and price. Storing a deque offset would require updates when earlier orders leave. Instead, find the level and scan just that queue. An ordered removal preserves FIFO. Expected cost is O(log(P + 1) + Q) for P levels and Q orders at the target level. Only fully consumed or cancelled orders leave the index. Debug builds check the index against the queues after every command. The Python oracle scans its independent list.

Try [B1](tests/cancel.txt). With three sellers offering two each, remove the middle seller. A buyer taking three must fill #1 for two then #3 for one. Cancelling #3 removes only its last lot. For every accepted order, original lots = filled + live + cancelled + expired. This checks order quantities. No financial balances are involved.

## Phase 1C · Sweep the book under a budget

Enter `MARKET trader_id SELL lots` or `MARKET trader_id BUY lots budget_paise`. Both use the same best-price and FIFO rules as limits. Market orders never join a queue. Rust's two market command variants make a missing buy budget or an extra sell budget impossible after parsing. A valid buy starts with NonZeroU128, while its working budget is a u128 because it may reach zero.

At a maker price of p ticks and remaining budget B paise, take min(requested remainder, maker remainder, floor(B / (5p))) lots. Subtract exactly 5p times the fill. The product is bounded by 5 × (2³² − 1)², safely within u128. The engine caps the quotient by the requested size before converting to u32. Recompute at every new price.

Try these commands in an empty session.

```text
LIMIT 1 SELL 1 100
LIMIT 2 SELL 2 101
MARKET 3 BUY 3 1509
MARKET 3 BUY 2 505
```

The first buy pays 500 + 505 paise. Its remaining 504 cannot purchase the last lot, so one expires with Budget. The second buy takes that last lot and expires one with NoLiquidity. When several stops coincide, check completion, liquidity, self-trade and then budget in that order. C5 in [the market fixtures](tests/market.txt) exercises a self-cross when the remaining budget is already zero.

The budget is a per-command simulated spending ceiling. A trader has no persistent cash or inventory balance yet.

## Phase 1D · Differential testing and independent invariants

A seed initializes a local pseudorandom generator. [The generator](tests/generated.py) chooses inputs from submission history without consulting either matcher. A cancellation may legitimately target an already filled order. Each scenario starts empty. Seed modulo five selects balanced flow, tight FIFO queues, deeper sweeps, thin liquidity or integer boundaries. These are testing workloads. They do not estimate real-world market frequencies.

Run both Cargo test profiles first, then try a single scenario.

```sh
python3 tests/generated.py --seed 42
python3 tests/generated.py --seed 42 --emit > target/seed42.txt
target/debug/exchange < target/seed42.txt
```

The full campaign runs seeds 0 through 99 with 1,000 commands each. For reproducibility, keep the generator, Python version and seed together. Check the input digest in [ROADMAP.md](ROADMAP.md) when reproducing the full run.

**Three checks answer different questions.**

1. Does Rust agree with the Python linear scan? Compare every trade, disposition and ordered snapshot after each command.
2. Is output repeatable? Compare both runs of each profile to the same expected bytes.
3. Could the two algorithms share a mistake? Audit the observed transcript. The previous opposite queue, in price-time order, determines the only eligible maker prefix. Verify every fill is maximal, every stop reason is justified and rejected requests preserve the previous book. Reconstruct original, filled, cancelled, expired and live lots for every order. Hand-worked transcripts also check both implementations against fixed expectations.

If a report first differs at command k, [the runner](tests/generated.py) saves commands 1 through k in `target/failure-<seed>.txt`. This is the shortest failing **prefix** for that comparison. An even smaller example might be possible by removing unrelated earlier commands and remapping IDs.

**Checkpoint.** In [D2](tests/regression.txt), price and quantity both equal 2³² − 1. Set the budget one paise below their product times five. Can the buyer afford the final lot? Exactly one lot must expire. Rounding the affordable quantity up would overspend the simulated budget.

## Phase 2 · Financial contract before implementation

### Opening endowments and the conservation boundary

Use a separate `--funded` session. The existing matching-only CLI is a Phase 1 test harness. It cannot submit to a funded book. A funded book starts empty. `CREATE trader cash_paise lots basis_ticks` gives an account simulated assets once. Basis is a per-unit acquisition price, positive for inventory and zero for an empty position. `START` seals the accounts and fixes total cash and SIM units. Before START, creation changes totals by design. Afterwards no deposits, creation or reinitialization are allowed. Setup and read-only inspection are control operations outside trading sequence numbers. Each nonblank trading request consumes one number, including a reject.

### Atomicity and rollback

The atomic unit is one sequenced command including **all** maker fills. One writer stages a copy of the book, index, account ledger, cost lots and last price. Validate and reserve before matching. Settle fills in order, release excess, reconcile the staged state and replace the live state only on success. No intermediate trade or balance is published. Any rejection, including a checked arithmetic or accounting error after a fill, discards the copy and emits a rejection with only the sequence advanced. Sequence exhaustion halts without advancing. A legitimate partial execution followed by expiry commits its fills. There is no crash recovery or guarantee of delivery following an output failure. In-memory copying costs linear time and space per command and is a deliberate V1 correctness trade-off.

### Pre-trade risk and delivery

The combined simulator models the broker's credit checks and immediate delivery-versus-payment alongside matching. No real money, fees, borrowing or short positions. Reserve limit × quantity × 5 paise for a bid, the full requested budget for a market buy, or the entire sell quantity. Reject if available assets cannot cover the full request, even if the visible book would execute less. Transfer each fill's actual value from buyer to seller and its units in reverse. The resting maker's reservation declines exactly by what it delivers. For the incoming side, release the initial hold less actual consumption less the residual live obligation. A market expiry has zero live obligation. Cancel releases the old remainder without undoing trades.

For example, starting with 20,000 paise, bidding for two at 2000 ticks locks 20,000. If one executes at 1900 ticks, pay 9,500, keep 10,000 held and return 500 to available cash. Cancelling frees the last 10,000. Other live orders retain their own obligations.

### Exact P&L policy

Opening inventory forms the oldest cost lot. Append purchases at actual fill prices. On sale, consume oldest costs first, splitting lots if needed. Reserving stock does not sell it. FIFO for accounting follows acquisition order, independent of the matching queue. Realized P&L is cumulative proceeds minus disposed cost. Unrealized P&L is all remaining units (including reserved units) at the most recent SIM execution less their open cost. A flat account has zero unrealized P&L. Before any trade, a nonempty position has unknown mark, unrealized P&L and equity. A quote or rejection never changes the mark. Marked equity includes all cash, including holds.

Use integer paise and signed P&L. Limit total opening cash to 2^126 paise and total units to u64::MAX. The largest possible marked or cost value is below 2^99 paise with u32 tick prices. This leaves room for signed i128 differences. The identity realized = current total cash + open cost − opening cash − opening cost checks FIFO settlement without using a market price.

### Run the funded demo

```sh
source "$HOME/.cargo/env"
cargo run --offline --locked --quiet -- --funded < examples/funded.txt
```

Omit the input redirection for interactive use. Each process starts a fresh simulated session. The plain executable still launches the original matching-only harness. Use `--funded` for **all** financial experiments.

| Command | Meaning |
|---|---|
| `CREATE 1 20000 0 0` | Give trader 1 ₹200 and zero units. The last field must be zero when opening inventory is zero. |
| `CREATE 2 0 2 1800` | Give trader 2 two units with a cost of 1800 ticks (₹90) each. |
| `START` | Close initialization. Only existing traders can now trade. |
| `LIMIT 2 SELL 1 1900` | Hold one unit for ask #1. |
| `LIMIT 1 BUY 2 2000` | Take one at 1900, rest one at 2000 as #2 and release 500 paise. |
| `ACCOUNT 1` | Inspect the buyer without consuming an order ID. |
| `CANCEL 1 2` | Release 10,000 paise. Available cash becomes 10,500. |
| `LIMIT 2 SELL 1 2100` | Offer the seller's last unit as #4. |
| `MARKET 1 BUY 2 10500` | Buy one at 2100. Expire one with NoLiquidity because the book is empty. |
| `PORTFOLIO` | Show all accounts in trader ID order and end with EndPortfolio. |

In the output, cash and units are **available** assets. Add held_cash and held_units respectively to get ownership totals. Cost is the total remaining basis in paise. All monetary fields except mark_ticks are in paise. The last trade is an indicative mark, not a guarantee that the position can be sold for that amount.

The demo starts and ends with 20,000 paise and two units across both traders. Trader 1 pays 9,500 + 10,500, holds both units worth 21,000 at the last trade, and has 1,000 unrealized profit. Trader 2 receives 20,000 against 18,000 of opening cost and realizes 2,000. P&L need not sum to zero because inventory has been revalued. Revaluation creates neither cash nor units.

### Design and verification notes

[FundedSession](src/funded.rs) keeps the original book read-only outside the transaction boundary. A Pending value carries the exact reservation into settlement. Each fill identifies its maker's owner even if the order is gone from the final book. The [ledger](src/accounts.rs) uses checked debits, a sorted trader map and a deque of acquisition lots. Its separate scan of live orders and costs catches a stranded hold even if total cash still balances. Full cloning and reconciliation can become expensive with many open orders and acquisition lots. No throughput target has been tested.

[The Python financial model](tests/funded_reference.py) stores total assets, derives holds from the flat list and reconstructs FIFO basis backwards from the newest purchases still owned. Rust consumes oldest lots forward. [The transcript audit](tests/verify_funded.py) also reconstructs obligations from the printed Rust queues, tests nonnegative balances, checks unchanged snapshots after rejects, and reconciles equity to opening value plus realized and unrealized P&L when marked.

**Checkpoint.** Buy one lot at 80 ticks and two at 100. Sell two at 95. How can the sale be profitable while the remaining position shows a loss? The two sold costs are 400 and 500 paise against 950 received, giving +50 realized. The remaining 500-paise lot is marked at 475, giving −25 unrealized.

## Phase 3 · Recording, replay and interrupted writes

```sh
source "$HOME/.cargo/env"
cargo build --release --offline --locked
target/release/exchange --funded --record target/run.log < examples/funded.txt
target/release/exchange --replay target/run.log
printf 'PORTFOLIO\n' | target/release/exchange --resume target/run.log
```

Pick an unused path. Omit --funded for a matching-only journal. A new recording refuses to overwrite any existing path. Replay regenerates stdout and verifies every outcome and state. Compare the summary on stderr and require a successful exit. Output before a later verification failure covers only the verified prefix. Resume reconstructs state without republishing old reports, then accepts new input. The OS advisory lock excludes a second cooperating writer. Readers take shared locks.

### V1 record schema

A UTF-8 header is `EXCHANGE/1 MODE` followed by LF. Each nonblank input, including setup, inspections and rejections, produces one LF-terminated event batch. Fields are separated by one space.

```text
V1 record_number previous_checksum state_checksum hex_input hex_output record_checksum
```

Records start at 1. The initial previous checksum covers the full header including LF. The record checksum covers the bytes through hex_output. Hex encodes the UTF-8 request without its line ending and the complete ordered report including line endings. The state fingerprint covers the sequence and price-ordered queues, plus funded initialization, balances, opening allocations, realized P&L, FIFO lots and mark. The ID index is derived. No hash-map iteration or wall clock affects the fingerprint. Checksums are lowercase 16-digit FNV-1a 64-bit, intended for accidental damage only. A valid record chain cannot detect removal of a whole suffix without an external trusted head. Unsupported schemas fail closed. Changing command, event or canonical-state formats requires a new version or compatible reader.

### Durability boundary

One session writer stages the result privately, appends the complete event batch, calls file sync_all and only then writes stdout. Creation also syncs the parent directory. An I/O error stops the process. Recovery re-executes from the beginning in linear record order, verifying each result before advancing. Cost includes re-running matching and serializing state. Committed records are append-only. Strict replay rejects an unterminated tail. Only explicit resume discards that uncommitted suffix after verifying the prefix, syncs the truncation and continues. A damaged header or invalid complete record aborts without repair. Preserve a copy before recovery if investigating corruption.

A process kill after a successful acknowledgement preserves the synced record under normal filesystem guarantees. A crash before acknowledgement may still leave a complete record. Inspect replay before retrying, because the CLI has no request deduplication. A file sync is subject to filesystem and device guarantees. No replication, power-loss fault test, checkpoint or malicious-tamper protection is implied.

### Measuring the transaction cost

[Benchmark methods and measured results](benchmarks/README.md) distinguish orders per elapsed second from individual call latencies. P99 uses the sorted observation at rank ceil(0.99 × count). Clone plus drop measures the price of keeping a rollback copy in isolation. The single-order clock control matters for very fast calls. Do not infer queueing behavior from a serial driver.

## Phase 4 · Separate books, shared purchasing power

The demonstration universe consists of three synthetic instruments in the same simulated currency. ALPHA trades in 5-paise ticks, BETA in 10-paise ticks and GAMMA in 1-paise ticks. Each lot is one unit. [Run the demonstration](RUNBOOK.md#run-the-cli) and inspect [its command stream](examples/multi.txt).

### One sequencer and one ledger

A resting buy for q lots of symbol s at p ticks commits q × p × tick_paise(s). Sum these commitments over every live bid belonging to a trader. Subtract the result from that trader's total cash to find available cash. In contrast, a sell reserves only units of its own instrument. No amount of ALPHA stock can deliver a BETA sale.

Trader 1 starts with 20,000 paise. A bid for one ALPHA at 2000 ticks holds 10,000. Two BETA at 800 ticks need 16,000, so request #2 fails. One BETA at the same price needs 8,000 and can rest as #3. The two live bids now lock 18,000 paise. A single writer checks and commits in global sequence order, even though the price queues and marks are separate. Requests #1 and #3 can coexist without double spending.

[The generic ledger](src/accounts.rs) uses Rust's const generics. Ledger<1> and Ledger<3> share reserve, settlement and reconciliation logic. There is one cash balance per trader and one FIFO position per symbol. Fixed arrays make the instrument set explicit and bounded. Changing the universe requires a code and schema decision. [The venue](src/multi.rs) routes requests to one book and commits the copied state only after every book's commitments reconcile. Per-symbol execution history retains global maker and taker IDs, lots and ticks. The last trade on that symbol alone determines its mark.

### Portfolio arithmetic

For each instrument, marked value is (available + held units) × last ticks × tick value. Unrealized P&L equals marked value less remaining FIFO cost. Realized P&L is the sum of realized gains across the separate acquisition queues. Equity is total cash counted **once**, plus all marked values. A missing mark on an open position makes combined unrealized P&L and equity unknown. Flat unmarked positions contribute zero. Commands and rejects on another book do not change the mark.

Check trader 2 after the demo. Proceeds are 10,000 + 8,000 + 1,900 = 19,900 paise. Disposed costs are 9,000 + 7,000 + 1,500 = 17,500, giving 2,400 realized. Remaining units are worth 29,900 with a 26,500 basis, giving 3,400 unrealized. Equity is 49,800. All amounts are simulated.

### Verification and limits

Global cash must equal the starting total. For each of the three instruments separately, the sum of all available and reserved units must equal that symbol's starting supply. A sum across symbols could conceal a transfer into the wrong asset. [The Python reference](tests/multi_reference.py) uses flat lists, derives holds independently and prices the newest unsold acquisitions. [The transcript audit](tests/verify_multi.py) independently reconstructs obligations from all three printed books and checks the portfolio identity after each request.

The multi journal stores the same V1 event envelope with a multi header. Its state hash includes the metadata, global sequence, books, trade histories, endowments and FIFO ledger. The compatibility fixture [recorded before the refactor](tests/phase3-v1.log) guards the single-instrument format. Retaining the complete history in the transaction copy and checksumming it per record makes long sessions increasingly costly. The Phase 3 figures apply to the earlier single-instrument build.

## Phase 5 · From a CLI to concurrent clients

### Order entry and market data

An order entry channel answers a private question, “What happened to my instruction?” A market data feed answers a shared question, “What changed in the market?” This is the distinction between a venue's execution reports and its depth feed. Our simulator uses one local process for both. Private balances and live order lists belong only to the authenticated account. A public price level reveals total size, without the identity of each owner.

A socket can spend most of its lifetime waiting for bytes. Async tasks can yield while waiting, so many clients can share a runtime. They never own a writable reference to the venue. A bounded FIFO channel moves requests to a single dedicated OS thread, which can also wait on disk without blocking socket tasks. One reply channel carries each result. The advantage over a lock around each symbol is that risk checks and the shared cash transfer have one ordering across **all** books. The cost is head-of-line blocking, especially during a disk sync.

Imagine two bids each requiring 60,000 paise against 100,000 available. Either can win the race. Once one reserves 60,000, the other sees 40,000 and must fail. Arrival timestamps cannot decide the race reliably. Queue order does. For a backlog of k requests and service rate r commands/s, the approximate extra wait is k/r seconds under steady service. A full queue rejects new work before sequencing it. Bounding the queue limits pending commands, not the number of open sockets or the size of a long session.

### The lost acknowledgement

Consider a committed order #17. The server has synced its result but the connection drops before the client reads it. A timeout cannot tell the client whether it owns an order. Retry the **same** payload with the same client request ID. The sequencer indexes (account, request ID) and returns the stored outcome. Conflicting reuse is an error. Store rejections too. Otherwise, a refused bid retried after a deposit of sale proceeds could unexpectedly become live.

A hash lookup costs expected O(1) and the index costs O(R) entries for R distinct requests plus the results. The durable journal binds the input and acknowledgement in one record. Replaying that record rebuilds the index alongside the engine. There is no second file whose last write could be ahead or behind. Without persistence, restarting loses both trading state and this protection.

### Reconstructing depth

The snapshot at sequence S and subscription to subsequent updates must be taken together. If we read the book and only later subscribe, a fill in between could vanish from the client's view. The single writer can perform both operations between commands. Each update has the next sequence and absolute quantities at changed prices. For example, 7 lots at 100 ticks followed by a fill of 3 yields a replacement size of 4. Size zero deletes the level. Keep quantities as integers even when drawing a chart.

**Checkpoint.** Your snapshot says 40. You receive 41, then 43. Can you apply 43 because its quantities are absolute? No. Update 42 might have removed a different price. Discard the incomplete view, obtain a fresh snapshot and continue from its successor. This also lets the server bound feed memory and disconnect or resynchronize slow consumers without blocking the book.

## Phase 6 · A terminal driven by executions

React renders one private snapshot plus public market history. [The feed reader](terminal/feed.ts) chains messages in arrival order. While fetching the history prefix through the snapshot's trade counts it queues later messages, then [applies](terminal/model.ts) absolute level changes to immutable views. requestAnimationFrame coalesces renders. Every delta still advances the sequence. A missing or repeated number invalidates the view. Account changes remount the reader with a fresh token. An HTTP acknowledgement gives feedback but never advances the feed.

### Time and price

The Rust tape has order sequences and no timestamps. Group consecutive executions into 2, 5, 10 or 20 fills per candle. Use the first, maximum, minimum and last price for open, high, low and close. Add lots once per fill for volume. ECharts expects [open, close, low, high]. The final bucket may be incomplete. A sweep can give several trades the same taker sequence. Horizontal distance measures activity. It cannot tell you how long a quiet interval lasted.

In [the charts](terminal/Chart.tsx), depth accumulates from the best quote outward on each side. The heatmap retains up to 160 observed book states per symbol. Each column is one observation and rows are distinct observed prices. Saturation measures lots relative to the maximum in view. A cancellation can change liquidity without creating a trade. On reconnect we discard the old window. The REST tape cannot reconstruct missed depth.

### Check a seeded ALPHA quote

At sequence 1488 the best bid and ask are 510 and 512 ticks. At five paise per tick the spread is ₹0.10 and midpoint ₹25.55. Eight bid lots and ten ask lots give full-book imbalance (8 − 10) / (8 + 10) = −11.11%. VWAP divides the sum of execution paise times lots by total executed lots. Use BigInt for both sums and round the displayed VWAP to the nearest paise. Midpoints retain half-paise precision. Percentages truncate toward zero at two decimals. Only presentation coordinates use floating point.

**Checkpoint.** If the best ask is cancelled, which of VWAP, spread and last execution price can change immediately? Only spread can change. If the last ask disappears, spread and midpoint become unknown.

The footer uses processed commands divided by process uptime and the gateway's mean service duration. A session left idle shows a declining average throughput. The Phase 5 benchmark separately measures client round trips. Account equity and FIFO gains are projections supplied directly by Rust.

## Phase 6.1 · Workstation analytics

**VWAP and moving averages answer different questions.** The amber line uses every print since the session opened, weighted by executed lots. At each bar boundary, divide the running sum of price times quantity by running volume. The last point includes the forming bar. A 10-bar simple moving average gives each of the most recent ten closes equal weight. SMA20 uses twenty closes. For a 5-fill chart the 10-bar window spans 50 executions when complete. Before enough bars exist the line is absent. Changing the bar size changes the moving averages and where VWAP is sampled. The final VWAP stays the same.

[The model](terminal/model.ts) keeps integer numerators and denominators in ticks until [chart projection](terminal/Chart.tsx). The execution ticket still converts rupees to exact paise and rejects off-grid limits. Example check — one lot at 100 ticks and three at 104 have VWAP 103 ticks. The mean of those two prices is 102.

**Inventory and liquidity.** Portfolio weights use marked value divided by total equity, including reserved assets. Truncating each percentage can leave a small rounding residual. The order table's notional uses remaining quantity at the limit. The microstructure table pairs levels by rank from each best quote. Its size histogram counts individual executions. One incoming order can therefore contribute several observations. Empty prices on the heatmap mean no resting size at that sampled price. Each column has equal width regardless of elapsed time.

**Monitoring.** The System workspace keeps up to 90 health observations in browser memory, polled every two seconds. Each bar shows the process average reported or derived at that poll. Hover for process uptime and value. The throughput average can fall while the exchange is idle. The mean service time excludes transport and queue delay. Sequence numbers shown by the WebSocket and a separate HTTP poll are captured at different moments. The feed checks continuity against the previous stream event. A difference between the two displays alone does not establish packet loss.

## Phase 7 · Artificial markets

### What generates prices?

An agent-based model specifies local rules and an interaction mechanism. We can prescribe a maker's willingness to sell without knowing whether a buyer will reach that ask. An execution requires two eligible orders, risk approval and a crossing price. Queue position, budget expiry and the identity of the resting party determine the outcome. If every participant submits only market orders to an empty book, there are no prints. That is a useful control experiment.

[The scheduler](gateway/src/agents/mod.rs) advances one trader decision per step. Each round permutes the population using Fisher–Yates. Each selected agent chooses one instrument, cancels its own previous quotes there, reads the resulting book and decides once. Other symbols keep their quotes. One decision can create zero, one or two new orders. Each cancel and submission, including a rejection, consumes its own exchange sequence. Reading and waiting do not. Manual instructions can enter between steps. A manual fill immediately updates the passive agent's fill count.

[The strategy module](gateway/src/agents/strategy.rs) uses a private SplitMix64 stream per agent initialized with (seed × 2³² + one-based agent index), and a separate shuffle stream initialized with seed. Draws reduce unsigned integers modulo the requested range, introducing a tiny modulo bias unless the range divides 2⁶⁴. These are reproducible pseudo-random choices. Each trader gets its own order cap drawn from 1 through max_lots, then draws q from 1 through that cap each turn. A private integer valuation bias is drawn from −8 through +8 ticks. The fixed seed, initial venue, configuration and same ordered manual interventions determine the trace. Wall-clock pacing never enters a signal. Identical random seeds alone cannot reproduce unscheduled human interaction.

### Six strategy rules

Let p be the last print in ticks or the opening reference B before any trade. B = (500, 130, 580) for ALPHA, BETA and GAMMA. These values are also opening FIFO cost bases. They never generate a print by themselves. Let b and a be the best bid and ask after removing the selected agent's prior quotes. A market buy reserves q × (a + 5) × tick_paise, using p when no ask exists. This is a total spending ceiling. A sell must reserve all q units. Each rule uses the same funding checks and maker-price matching as manual trading.

| Family | Local rule and units | Default |
|---|---|---|
| Maker | m = floor((a+b)/2) when both sides exist, otherwise p. For total position I, center c = m − trunc(skew × (I−40)/10). Clip c to keep c±d within positive u32 ticks. Bid q at c−d and offer q at c+d. Each leg is a separate limit. | d = 2 ticks, skew = 3 |
| Momentum | With W prints, D = newest price − oldest of those W prices. Buy aggressively when D ≥ d and sell when D ≤ −d. Otherwise wait. | W = 8, d = 2 ticks |
| Reversion | For the latest W prints use their population mean μ and standard deviation σ. Buy below μ, sell above μ when absolute z = abs(p−μ)/σ ≥ d/100. Wait during warmup, zero variance or zero deviation. | d = 100, one standard deviation |
| Noise | Draw buy or sell with equal probability. With probability d/100 submit a market order. Otherwise post a limit at p plus a uniformly drawn offset from −4 to +4 ticks. Limits are clipped to the tick range. | d = 45% |
| Fundamental | Static private value V = B + bias. Submit a buy limit at V if V−p ≥ d or sell limit at V if p−V ≥ d. The perceived edge may never execute. | d = 2 ticks |
| Taker | Always submit a market order for q lots. A Bernoulli draw selects buy with probability d/100 and sell otherwise. Thin liquidity may expire the remainder. | d = 50% |

**Why skew inventory?** At m = 500, d = 2 and I = 50 the default maker shifts its center down three ticks. Its bid is 495 and ask is 499. It is willing to sell more cheaply and pays less for additional exposure. Both prices might still be unattractive to the other traders. The quote can cross if conditions warrant it.

**Exact statistical decisions.** For S = Σpᵢ and Q = Σpᵢ², σ² = (WQ − S²)/W². Compare 10000(Wp − S)² with d²(WQ − S²) using i128. This avoids a floating-point threshold decision. The implementation bounds W at 64 and trades on historical prices only. The displayed volatility uses the same variance identity on price changes with integer square root and truncation to 0.01 tick. It is an event-based dispersion estimate with at least two changes, without annualization.

### Performance and experimental design

Each simulation account starts with ₹5,000 and 40 units per instrument. All 100 accounts are created before START. Dormant accounts do nothing. Together with manual accounts the closed system has 50,200,000 paise and 4,020 units of each asset. Opening inventory can be worth more or less at the first actual mark. Marked equity uses existing FIFO accounting, including held cash and held stock. Equity is unknown until every open position can be marked.

From the first valid equity E, maintain peak H = max(H,E) and maximum drawdown = max(previous, floor(10000(H−E)/H)) basis points for H positive. Sample at initialization, after logical steps and after intervening manual executions while active. Multiple samples at one step share a horizontal coordinate and the curve retains the latest at that step. The peak and drawdown cover the run even when older curve points roll off. Stop ends sampling. Continued manual trading can still change current marks. The equity axis fits the observed range. Always read absolute rupee values before interpreting a steep line.

Fills count executions involving each trader, including passive fills. Summing all agent fills double counts trades between agents. Orders and rejection rates exclude cancels. An expiry on an empty book is an accepted order with no execution. Group profit is summed across members and depends on population size. A positive result in this toy market is not evidence of a real trading advantage.

The [paired experiment](benchmarks/README.md#phase-7--agent-laboratory) changes only maker inventory skew. Compare final absolute deviation across matched seeds. A smaller terminal deviation can coexist with larger losses, so it is important to choose the outcome before comparing variants.

**Checkpoint.** How many trader turns occur in 2,000 steps with 100 agents? Each sees 20 turns, distributed randomly across three symbols. With 10 agents each sees 200. A fixed-step comparison controls total decisions and changes individual trading opportunities.

## Phase 8 · Stress experiments

### What can a controlled shock change?

An experimental arm owns a fresh Phase 7 Writer. The researcher changes which orders agents propose or which orders the venue admits. The order book still discovers every execution price. For example, bids of two lots at 500 and one at 497 face a five-lot market sale. Three lots execute, the rest expire and the last mark becomes 497. If bids had been empty, volume would have been zero and the mark unchanged. A severe liquidity crisis can therefore look calm on a price chart.

Each arm uses the same seed, population and shuffled rounds. The ordinary strategy runs even if the intervention replaces its output. That keeps agent random draws aligned while future observations diverge. A separate deterministic SplitMix64 draw keyed by seed and turn selects an intervention with approximate probability I/100. I is integer intensity. Logical turn t belongs to the shock exactly when B < t ≤ B+H for baseline B and duration H. Afterward ordinary decisions resume. Outstanding orders persist under normal cancellation rules, as can a previously triggered halt. Scenarios are hypotheses, with no requirement that prices fall.

| Scenario | Decision rule during the window |
|---|---|
| Flash | Selected non-makers redirect their turn to ALPHA and sell 2 + floor(I/10) lots at market. Quotes are finite and sell orders may exhaust them. |
| Withdrawal | At entry cancel all ALPHA quotes of the first ceil(I × maker count / 100) makers by ID. Suppress their new ALPHA quotes until recovery. They return on their own schedules. |
| Panic | A shared shock changes all six families' conditional sell propensity. A selected turn replaces ordinary orders with a two-lot market sale on its scheduled asset. Selection varies by turn. |
| Fundamental | ALPHA fundamental valuation becomes 500 + private bias − floor(500 I / 100) ticks. Existing strategy thresholds apply. Limit prices have a one-tick floor. |
| Contagion | Begin with flash selling. For the selected agent compute L = max(0, baseline ALPHA mark − current mark) × 5 × ALPHA units in paise. When L > 0 and available cash < 500000 + L, redirect the sale to BETA on even turns or GAMMA on odd turns. This synthetic cash-buffer policy can spread losses through shared funding. No forced overdraft or collateral borrowing. |
| Breaker | Both arms face flash pressure. Treatment checks ALPHA after each executing order in the window. If 10000 × (reference − last) ≥ threshold_bp × reference, close admission for the rest of the turn and the next halt turns. Reference starts at the baseline close or first available trade. Cancellations continue, new attempts are counted separately and discarded. Reopen with remaining FIFO orders and reset reference to the last trade. No call auction. Other assets remain open. |

The default comparator for the first five is an untreated market. The optional skew experiment instead applies the same scenario to both arms with different inventory coefficients throughout, including baseline. Other Phase 7 defaults remain fixed. Each trader first withdraws its old quotes on its decision symbol, as in Phase 7. Stopping discards both isolated ledgers. Finishing observes depth before cleanup and withdraws live orders before dropping the pair. The external manual venue keeps its original orders.

### Reading the measurements

Use marks only after actual trades. A missing estimate is null (—). Observations are after each turn. Unless specified, metrics cover shock and recovery, including the baseline closing mark as the initial reference. During the run calculations use only observations received so far.

- Price maximum drawdown is 100 × max over fills of (running high − price) / running high. At least two prices are needed. The chart samples current drawdown at turn close, so an intraturn extreme can exceed what is drawn. Aggregate portfolio drawdown uses the same formula on marked turn-end active equity. A single agent's exported maximum covers its entire marked path in integer bp. Summing all active equity cancels internal cash transfers. With N agents aggregate value in paise must equal N × (500000 + 40 × (5A + 10B + G)) for the three tick marks. This is an independent check on the ledger.
- Realized volatility is 100 √Σ[ln(pᵢ/pᵢ₋₁)]² across consecutive fills, unannualized. One observed return suffices. Trade frequency affects this measure. Pearson correlation uses paired log returns at synchronized nonoverlapping 20-turn closes from baseline end, carrying the last known marks. Require three complete paired returns and positive variance on both sides. Stale marks can attenuate correlation.
- Liquidity is displayed bid lots across all levels, including residual quotes during a halt. Depletion = 100 × (1 − mean shock depth / mean baseline depth), undefined for zero baseline. Negative values mean more bids. Spread expansion is mean shock spread minus mean baseline spread in ticks using two-sided observations only. Report shock two-sided availability separately to reveal selection. A displayed halted bid cannot be executed until reopening.
- Slippage = Σ qᵢ sᵢ (fillᵢ − touchᵢ) / Σ qᵢ ticks. s = +1 for buys and −1 for sells. Touch is the opposite best price immediately before each incoming order. In the example it costs one tick per executed lot. No fill means no estimate. Volume counts matched lots once. Rejection percent = 100 × rejects / admitted submissions, excluding cancels, halt blocks and treating expiry as accepted. No submissions means undefined.
- Recovery requires an observed shock trade below the last baseline mark. Count turns from shock end through the first recovery-period execution at or above that mark. A market that already bounced must still print there. Distinguish an absent reference or shock trade, no fall, recovery and right censoring at the observed horizon. A censored time remains null. For a separate restricted waiting-time comparison, min(T, horizon) is observable even if T is censored at that horizon.
- Strategy P&L sums realized plus marked unrealized FIFO paise since opening. An unmarked member makes its group total unknown. Exposure sums absolute deviations |units − 40| across members and symbols, in lots. No netting or value weighting. Portfolio P&L and price drawdown have different units and initial references.

For paired inference, form one difference per seed before resampling. Resampling individual trades would treat dependent observations as independent evidence. See the [research report](research/README.md). **Checkpoint.** When a breaker reduces executed volume, why might realized volatility fall even if the unobserved willingness to sell is unchanged?
