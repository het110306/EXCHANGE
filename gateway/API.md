# EXCHANGE gateway v1

All funds are simulated. This is a two-user local lab. The listener is restricted to IPv4 loopback. Do not forward the port. Use the same origin through a local dev proxy for the browser application. No cross-origin permissions, cookies, credentials in URLs, public listener or TLS. Store tokens outside the source tree. Whoever has a token controls that simulated trader.

## Session and wire types

`gateway-demo-v1` initializes each account with 100000 paise. Account 1 starts flat. Account 2 has 20 units of each instrument with opening basis 1800 ALPHA, 700 BETA and 1500 GAMMA ticks. Symbols have tick sizes of 5, 10 and 1 paise respectively. Each lot represents one unit. All HTTP routes below use prefix `/v1` and require `Authorization: Bearer <token>` except the WebSocket upgrade. The token selects the trader. Requests cannot specify another account.

Integer fields are JSON **strings**, including IDs, sequences, ticks, quantities, counters, money and signed P&L. Use BigInt in TypeScript, with decimal string conversion at the JSON boundary. Positive inputs use ASCII digits without signs, whitespace or leading zeros. Use null for unknown marks, valuations and unavailable quotes. Never round a paise amount through Number.

| Method and path | Result alongside global sequence |
|---|---|
| GET /instruments | instruments array of symbol, tick_paise, lot_size and synthetic flag |
| GET /books/{symbol} | book with aggregated bids descending and asks ascending, plus stats |
| GET /trades/{symbol} | trades in execution order, offset and total. Optional decimal offset (default 0) and limit (default 100, maximum 500) |
| GET /account | account with trader ID, available and held cash in paise and own live orders |
| GET /portfolio | portfolio with positions, available and held lots, basis, realized and unrealized P&L, marked values and aggregate equity |
| GET /snapshot | Full current WebSocket snapshot for this account |
| GET /health | mode, queue, service and stream counters |
| POST /orders | Submit limit, market_buy or market_sell |
| POST /cancellations | Cancel the entire live remainder of an owned order on one book |
| GET /ws | WebSocket upgrade followed by first-frame authentication |

### Trading

Send application/json, at most 8192 bytes. One object per request. Unknown or inapplicable fields are invalid. Select one of the first three shapes for orders and the last for cancellations.

```json
{"request_id":"ticket-1","symbol":"ALPHA","kind":"limit","side":"sell","lots":"3","ticks":"2000"}
{"request_id":"ticket-2","symbol":"ALPHA","kind":"market_buy","lots":"3","budget_paise":"20000"}
{"request_id":"ticket-3","symbol":"BETA","kind":"market_sell","lots":"1"}
{"request_id":"ticket-4","symbol":"ALPHA","order_id":"1"}
```

Side is buy or sell. Lots and ticks fit positive u32, order IDs positive u64 and budgets positive u128. Request IDs contain 1–64 ASCII letters, digits, underscores or hyphens. Generate a fresh ID per intent, e.g. crypto.randomUUID(). Both write routes share the same key space within an account. Identical retries return the original HTTP status, sequence and receipt even after a later fill or rejection. Conflicting reuse returns 409. A retry never creates another feed event. Durable recovery rebuilds these keys from the session log. Starting a fresh session discards them. After a disconnect or ambiguous response, retry the identical intent only in the same session.

Accepted dispositions are rested, filled, cancelled, expired_self_trade, expired_budget and expired_no_liquidity. Trades list maker and taker order IDs, lots and ticks in matching order. Submit sequence equals the new order ID, where applicable. A single request may emit several trades. Use the (symbol, maker, taker) tuple to identify an individual execution. A rejection has status rejected and an error object with code. Include only sequenced results in the timeline.

### Stream recovery

Send `{"token":"..."}` as the first text message. Consume a snapshot before displaying live data. It covers all books, your account and your portfolio at the same sequence. History is independently paged. To backfill the tape, buffer live updates, load the history prefix through the snapshot's trade count for each symbol and then apply the buffered trades.

Advance by exactly one per update across **all** symbols, including no-op updates for engine rejects. Replace that user's account and portfolio. For a non-null market, replace stats, append trades, and apply each change keyed by (symbol, side, ticks). A positive lots value replaces the level and zero deletes it. Re-sort prices numerically. A disconnected or stale socket must stop driving the UI. On an unexpected sequence, mark the display stale, close and reconnect with backoff. Replace the whole view on a new snapshot. Never merge updates from two connection generations. A reconnect can observe a lower sequence after a fresh in-memory start.

See [LiveFeed](client.py) for an executable cursor and [the demonstration](demo.py) for use with a fresh server. The example retries once on a broken socket or a sequence mismatch and replaces its view. The test driver has a five-second read timeout. A long-lived application should distinguish idle markets from disconnected sessions.

### Client reference types

These declarations describe JSON. The server guarantees ordering within each feed. An HTTP response and the corresponding socket message can arrive in either order. Never advance the socket cursor from a REST receipt.

```ts
type Decimal = string
type SymbolName = 'ALPHA' | 'BETA' | 'GAMMA'
type Level = { ticks: Decimal, lots: Decimal }
type Change = Level & { side: 'buy' | 'sell' }
type Trade = Level & { maker: Decimal, taker: Decimal }
type Stats = {
  best_bid_ticks: Decimal | null, best_ask_ticks: Decimal | null,
  spread_ticks: Decimal | null, last_ticks: Decimal | null,
  trade_count: Decimal, volume_lots: Decimal
}
type Book = { symbol: SymbolName, bids: Level[], asks: Level[], stats: Stats }
type Account = {
  trader: Decimal, available_paise: Decimal, held_paise: Decimal,
  orders: (Change & { symbol: SymbolName, order_id: Decimal })[]
}
type Pnl = { realized_paise: Decimal, unrealized_paise: Decimal | null }
type Position = Pnl & {
  symbol: SymbolName, mark_ticks: Decimal | null,
  available_lots: Decimal, held_lots: Decimal,
  cost_paise: Decimal, value_paise: Decimal | null
}
type Portfolio = Pnl & { positions: Position[], equity_paise: Decimal | null }
type PrivateView = { sequence: Decimal, account: Account, portfolio: Portfolio }
type Snapshot = PrivateView & { type: 'snapshot', books: Book[] }
type Update = PrivateView & {
  type: 'update',
  market: null | { symbol: SymbolName, changes: Change[], trades: Trade[], stats: Stats }
}
type Problem = { error: { code: string } }
type Feed = Snapshot | Update | Problem | { type: 'gap' }
type Receipt = {
  sequence: Decimal, request_id: string, symbol: SymbolName, trades: Trade[],
  unfilled_lots: Decimal, order_id?: Decimal, error?: { code: string },
  status: 'rested' | 'filled' | 'cancelled' | 'expired_self_trade' |
          'expired_budget' | 'expired_no_liquidity' | 'rejected'
}
```

Unfilled lots give the resting, expired or cancelled remainder, zero for fills and rejects. Only a cancellation receipt names the target in order_id. Stats are session totals for that instrument. Each execution contributes its lots once. Spread equals best ask minus best bid in ticks when both exist. Open orders are the remaining live limits. Cost is the entire remaining FIFO cost. Equity counts reserved and available cash plus all marked inventory.

### Errors, backpressure and monitoring

| HTTP | Meaning and action |
|---|---|
| 200 | Snapshot, query or accepted trading result. Expiry can include fills. |
| 400 / 404 / 405 / 413 / 415 | Fix the request. Examples include InvalidBody, InvalidRequestId, InvalidInteger, OutOfRange, UnknownInstrument, InvalidPage, MethodNotAllowed, BodyTooLarge and ExpectedJson. An unknown symbol in a write is 400, in a read 404. |
| 401 | Unauthorized. Check the account token. |
| 409 | RequestIdConflict. Inspect the original intent before placing anything else. |
| 422 | Sequenced rejection receipt. Includes InsufficientFunds, InsufficientInventory, UnknownOrder or NotOwner. Retrying that key returns the same rejection. |
| 429 | QueueFull. This attempt was never admitted. Back off and retry the same key. |
| 503 | SequencerStopped. Recover the durable session before retrying. The last outcome may be uncertain. |

Application errors other than 422 have shape Problem. HTTP framing errors can be handled by the HTTP stack before routing. Only new validated trading requests enter the engine. An engine reject produces a contiguous update with null market. No request ID or rejection reason goes to other clients. Command activity and global order IDs are observable.

The queue holds 128 waiting jobs including reads. Each account has a 64-message broadcast buffer shared by its subscribers. On server-detected overflow, expect a gap frame followed by an authoritative replacement snapshot, or a disconnect. A transport still blocking after five seconds is dropped. Authenticate within five seconds in one text message up to 1024 bytes. After login the stream is receive-only except WebSocket control frames. Errors terminate the stream. There is no historical delta replay endpoint.

Health returns status, mode, sequence, uptime_ms, processed, mean_service_ns, queue_capacity, queue_depth, queue_full, duplicates, conflicts, subscribers and resyncs. Process counters restart on resume. Processed includes new engine rejects. Mean service time covers new-command execution, any journal write and feed projection through broadcast enqueue. It is null until the first new command. It excludes queue wait and socket delivery. Health itself uses the queue, so overload or a stopped writer can return 429 or 503.

### Durable mode

The gateway uses the [V1 journal envelope](../LEARNING.md#v1-record-schema) with mode gateway-demo-v1. It fixes opening allocations, instrument rules and receipt serialization. Use the gateway's --resume for these files. CLI journals are a separate mode. Each new intent stores a normalized typed input, authenticated trader ID and deterministic receipt. The state digest covers the canonical MultiSession. The verified input and output chain reconstructs the retry index. No password or bearer token belongs in the log. Protect it like the full simulated ledger.

Recovery verifies the complete prefix before accepting requests and removes only an incomplete final fragment. File locking excludes a second writer. Sync precedes acknowledgement and publication. A writer I/O failure closes the sequencer and its feeds. Stop that process, investigate storage, then resume the same journal with the correct account-to-token mapping. A complete last record can survive an interrupted response. Keep the session path and use the same request ID. There is no replication, checkpoint, external chain anchor or protection against intentional log rewriting.

## Phase 7 lab extension

Launch with `--lab` for a fresh in-memory research venue. This is the terminal launcher's default. Existing memory and durable sessions keep the two-account rules above. The lab adds private simulation accounts 3–102 at initialization. Neither user token can trade as one of them. Both tokens may inspect simulated agents and control the shared run. Manual account information remains scoped to its token. All routes still bind to loopback. Health mode is lab.

GET /v1/agents returns mode, global sequence, logical step, config, agents, logs and markets. Mode is Idle, Paused, Running, Stopped or Complete. Non-lab gateways return only mode Unavailable. In the lab each row includes its strategy, parameters, counters, last 120 marked [step, equity_paise] points, trailing exposure and maximum drawdown in basis points. Inventory and held quantities are in ALPHA, BETA, GAMMA order. Inventory includes held units. Cash means free paise and reserved means held paise. Logs keep the last 120 agent commands. Market sigma is population standard deviation of up to 64 recent execution price differences, in hundredths of a tick. Missing statistics are null. Bounded control parameters, counts and steps use JSON numbers. Financial amounts, sequence and trader IDs remain decimal strings. A lab poll and a WebSocket snapshot can have different sequences.

POST /v1/agents requires the usual bearer token and application/json. Example body for a paused experiment follows.

```json
{"action":"prepare","config":{"seed":1977,"counts":[3,1,1,2,1,2],"parameters":[2,2,100,45,2,50],"window":8,"skew":3,"max_lots":4,"horizon":2000,"speed":20}}
```

Use start with the same config for automatic pacing. Prepare and start are available only from Idle. Use a single action field for pause (Running), step or resume (Paused), or stop (Paused or Running). The speed action additionally takes speed from 1 to 100 while paused or running. Controls return accepted true. HTTP 409 indicates an incompatible mode, transition or configuration. Inspect state before retrying a control after transport loss. Step has no idempotency key. Trading requests retain their original protections. Stop and horizon completion are terminal and cancel outstanding agent orders. Manual orders retain their priority and remaining quantity unless traded or manually cancelled.

Counts are nonnegative and sum to 1–100. Family order is maker, momentum, reversion, noise, fundamental, taker. Their parameter ranges are 1–20, 1–100, 1–500, 0–100, 1–100 and 0–100. Valid window is 2–64, skew 0–20, max_lots 1–100, horizon 1–10000 and seed unsigned 32-bit. See [the model](../LEARNING.md#phase-7--artificial-markets) for units.

## Deep-book pairs

Optional. Add a `deep` object beside `design` in the offset-zero request below. Without it nothing changes.

```json
{"id":"deep-1","offset":0,"deep":{"withdraw":90,"levels":true},"design":{"scenario":"Crash","seed":1,"counts":[15,5,5,10,5,10],"baseline":2000,"shock":200,"recovery":600,"intensity":65,"threshold":60,"halt":50,"skew":3}}
```

Each active agent opens with 50,000,000 paise and 4,000 units per symbol, and makers quote a 48-level ALPHA ladder. Withdraw is the percentage of makers (1–100, rounded up) that leave ALPHA during the shock. Scenario must be Crash (forced selling in both arms, withdrawal in treatment only) or Withdrawal (no selling in either arm). Crash requires deep, and control_skew must be null.

Each row gains forced, [requested,filled] lots of forced selling, and edge, the lowest bid in the latest ladder of the first maker that stays. With levels true it also gains levels, ALPHA [bids,asks] after the turn, each a price-ascending list of [ticks,lots]. Quantities are bounded by 200,020 units per asset. See [the frozen design](../docs/crash/PLAN.md).

## Phase 8 · Paired experiments

Authenticated POST /v1/experiment, --lab only. Each human token has one isolated pair slot. Starting with a fresh ID replaces the previous pair for that token. Reusing the current ID to start again fails with 409. Avoid concurrent tabs on one token. Try-lock admission happens before spawning blocking work. An occupied slot returns 429. The main sequencer and its sequence numbers are independent. There is no manual order route into either copy.

```json
{"id":"study-1","offset":0,"design":{"scenario":"Breaker","seed":1,"counts":[15,5,5,10,5,10],"baseline":500,"shock":200,"recovery":600,"intensity":65,"threshold":60,"halt":50,"skew":3,"control_skew":null}}
```

Supply a new ID of 1–64 bytes. Scenario is Flash, Withdrawal, Panic, Fundamental, Contagion or Breaker. Three positive turn counts sum to at most 10,000. Intensity is 1–100 percent, threshold 1–10,000 bp and halt 1–10,000 turns. Counts, seed and skew follow Phase 7. Null or omitted control_skew uses the scenario comparator. A control_skew of 0–20 gives both arms the same shock and overrides control maker skew from initialization.

Each response contains [control,treatment]. Each has rows for up to 100 further turns, events as [one-based turn,description] and a replacement snapshot of active agents. Send {"id":"study-1","offset":100} for the next block. Pausing withholds requests. Stop/reset sends {"id":"study-1","offset":100,"reset":true} to drop the matching slot. Completion automatically drops it. A wrong cursor or run ID fails with 409. After a lost response, restart at zero with a new ID and the same design. Partial work cannot be resumed after process loss.

Row books follow ALPHA, BETA, GAMMA, each [last ticks or null,bid lots,ask lots,spread ticks or null]. Asset is the zero-based symbol for the turn. Fills are [ticks,lots,opposite touch ticks before the order,buy aggressor]. Orders exclude cancels and blocked attempts. Rejects are engine rejections. Blocked counts halt refusals. Equity is aggregate active paise or null. Agents have zero-based family, numeric ID, inventory totals by symbol, cumulative orders and rejects, FIFO realized and unrealized paise, and maximum drawdown in bp from first marked equity. Exact signed money is a decimal string. Tick and quantity numbers are bounded by u32 prices and 4,020 units per asset. See [measurement rules](../LEARNING.md#phase-8--stress-experiments).
