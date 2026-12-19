# EXCHANGE operator guide

[Project overview](README.md) · [Release verification](RELEASE.md)

Local, single-writer exchange simulator. All instruments and money are synthetic. No real trading connections or external services. The Rust CLI and engine use only the standard library. The separate [gateway](gateway/API.md) package adds Axum, Tokio, Serde and serde_json.

## Phase 8 · Market crisis laboratory

[Launch locally](#launch), log in and press **6** or enter **LAB** in the command bar. No seeded demo is needed. To reproduce [the screenshot](terminal/shots/lab.png), choose Circuit breaker, set seed 1 and keep the other defaults. Start the pair. ALPHA halts after turn 521 in treatment and reopens on 572. Compare the orange treatment with the blue control. Switch assets in Market path and switch arms in the correlation panel. The top ticker and bottom connection status refer to the separate manual venue.

Choose flash selling, maker withdrawal, panic, valuation cut, capital contagion or a breaker. Set population, phase lengths, intensity and maker skew. **Control** chooses an untreated comparator (flash without a halt for breakers) or a symmetric maker policy under the same shock. Up to 100 active agents per arm and 10,000 total turns per arm. A turn gives one agent a decision.

Pause stops requesting new blocks after any current 100-turn block. Resume continues the same pair. Stop discards the isolated engines and leaves the observed prefix available. Export before Reset, account switching or reloading. JSON includes configuration, raw rows, agents, events and results. CSV encodes the same tree as path and JSON value per row. Reset clears results and unlocks configuration without restarting. Each login token has one slot. An interrupted tab leaves at most one inactive pair, replaced on next start. A communication error requires reset and rerun. Phase 7 Agents and manual trades continue independently.

[Read the three studies and reproduce all 180 pairs](research/README.md) · [Raw data](research/runs.jsonl.gz) · [Paired results](research/paired.csv) · [Intervals](research/summary.csv) · [Model and equations](LEARNING.md#phase-8--stress-experiments)

## Phase 7 · Agent laboratory

[Launch the workstation](#launch) and log in. Press **5** or select **Agents** before loading the fixed demo. Select 10, 50 or 100 active agents and a seed. **Prepare** starts paused, **Step** gives one trader a turn and **Resume** starts automatic pacing. Alternatively choose **Start** directly. Adjust Speed while running. Pause keeps orders live. Stop and the step limit withdraw the remaining agent orders. For a new experiment stop the launcher and run `npm start` again. Each launch starts with fresh funds.

The simulation continues while you use the other tabs or close the browser, up to the configured horizon. Press **1** to submit a manual order against the same book. Return to **5**, pause and click a ledger row for its equity curve. Hover inventory for held units and activity outcomes for full reasons. Prices in the AGENTS workspace use ticks. Cash, equity and P&L use rupees. σ ΔP measures the dispersion of up to 64 recent price changes in ticks. Unmarked values display —.

For a reproducible baseline, use a clean session with identical parameters and no manual or demo orders. Agent capital is independent of the two human accounts. One in-memory run per launcher is supported. The standard durable gateway remains available separately for manual sessions.

- [Strategy rules and assumptions](LEARNING.md#phase-7--artificial-markets)
- [Agent controls and API contract](gateway/API.md#phase-7-lab-extension)
- [Population measurements and paired experiment](benchmarks/README.md#phase-7--agent-laboratory)

## Phase 6 · Trading terminal

### Phase 6.1 · Institutional workstation

| Workspace | 1440 × 900 | 1280 × 800 |
|---|---|---|
| Trading | [Open](terminal/shots/trading.png) | [Open](terminal/shots/trading-1280.png) |
| Portfolio | [Open](terminal/shots/portfolio.png) | [Open](terminal/shots/portfolio-1280.png) |
| Microstructure | [Open](terminal/shots/microstructure.png) | [Open](terminal/shots/microstructure-1280.png) |
| System | [Open](terminal/shots/system.png) | [Open](terminal/shots/system-1280.png) |
| Agents | [Open](terminal/shots/agents.png) | [Open](terminal/shots/agents-1280.png) |
| LAB | [Open](terminal/shots/lab.png) | [Open](terminal/shots/lab-1280.png) |

Press **1–6** for the workspaces in that order. Press **/** to focus the command bar. Enter a workspace name, a symbol or Price, Depth or Liquidity and press Enter. Escape returns focus to the workspace. Commands only navigate. No keyboard shortcut submits an order.

Drag the divider between the price chart and depth ladder to resize the left column. Double-click to restore its width. The chart buttons toggle VWAP, SMA10 and SMA20. Hover for [linked price and volume details](terminal/shots/crosshair.png). The [depth curve](terminal/shots/depth.png) cumulates displayed lots. The [liquidity heatmap](terminal/shots/liquidity.png) covers the latest 160 observations for the selected symbol.

The header identifies the finite demo when run from this login. Live simulation refers to a connected local simulated session, including existing sessions whose seed origin the gateway cannot identify. Reconnecting replaces the book and history and clears the local depth window. The status bar reports the feed sequence, process throughput and service time. [Reading the analytics](LEARNING.md#phase-61--workstation-analytics).

### Launch

From the repository root on this Mac with Node 24 and Rust available, run the following. The frontend dependencies are installed locally. On a fresh checkout first run `npm ci --ignore-scripts --prefix terminal` and fetch the locked gateway crates as described below.

```sh
source "$HOME/.cargo/env"
cargo build --locked --offline --release --manifest-path gateway/Cargo.toml
cd terminal
npm run build
npm start
```

Open the printed loopback address. Paste the entire private token pair into the login field. Keep the console private. For the separate fixed Phase 6 walkthrough, click **Load seeded demo** once in the empty session and wait for sequence 1488. The finite script uses two simulated accounts, with no background traders. Select a symbol, zoom the price chart with the wheel, inspect Depth or Liquidity, then click a price in the book to fill a limit ticket. Prices and market buy budgets are in rupees. Quantities are whole lots. Use the account switch at the top right to change traders.

The launcher starts a fresh --lab gateway on an OS-assigned loopback port and Vite preview on 127.0.0.1 starting at port 4173. Use the printed URL. Stop with Control-C. For later launches use `cd terminal && npm start` from the root. Reloading requires login and resets observed depth history. For a separately started durable gateway use `npm run dev` inside terminal and paste both gateway tokens separated by a space in account order. Never expose these services beyond localhost.

Run `npm test` inside terminal after building. The test uses an OS-assigned gateway port, Vite preview starting from port 4180, installed Chrome, disposable credentials and an isolated fresh in-memory server. Regenerates screenshots with live process metrics. The terminal is designed for a desktop display of at least 1100 pixels wide and 725 pixels high.

## Phase 5 quick start

Use Rust stable with Cargo and Python 3.9+ from the repository root. The gateway dependencies are locked. On a new machine populate Cargo's cache once with `cargo fetch --locked --manifest-path gateway/Cargo.toml` before the offline build.

```sh
source "$HOME/.cargo/env"
cargo build --locked --offline --release --manifest-path gateway/Cargo.toml
python3 gateway/demo.py
```

The [demo](gateway/demo.py) starts and stops its own loopback server. A seller offers three ALPHA, a budgeted buy fills two, and a retry returns the same receipt. The seller cancels the last unit. Watch ask size go 3 → 1 → 0 while the buyer's available cash falls from 100000 to 80000 paise exactly once.

### Run a server manually

Generate two local credentials and start a background process in the same shell. Keep the tokens private. Only loopback IPv4 is supported. Do not forward this port. The server refuses missing, equal or short tokens.

```sh
export EXCHANGE_TOKEN_1="$(python3 -c 'import secrets; print(secrets.token_hex(24))')"
export EXCHANGE_TOKEN_2="$(python3 -c 'import secrets; print(secrets.token_hex(24))')"
gateway/target/release/gateway --memory --port 8080 &
exchange_pid=$!
```

Once it prints Listening, run the following in that shell. The second POST can be repeated without buying twice.

```sh
base=http://127.0.0.1:8080/v1
curl -sS -H "Authorization: Bearer $EXCHANGE_TOKEN_2" -H 'Content-Type: application/json' \
  -d '{"request_id":"ask","symbol":"ALPHA","kind":"limit","side":"sell","lots":"3","ticks":"2000"}' "$base/orders"
curl -sS -H "Authorization: Bearer $EXCHANGE_TOKEN_1" -H 'Content-Type: application/json' \
  -d '{"request_id":"buy","symbol":"ALPHA","kind":"market_buy","lots":"3","budget_paise":"20000"}' "$base/orders"
curl -sS -H "Authorization: Bearer $EXCHANGE_TOKEN_1" "$base/snapshot" | python3 -m json.tool
curl -sS -H "Authorization: Bearer $EXCHANGE_TOKEN_1" "$base/health"
kill "$exchange_pid"
```

For a new persistent session use `gateway/target/release/gateway --durable gateway/target/demo.log` instead. Stop it and continue with `gateway/target/release/gateway --resume gateway/target/demo.log`. Use the same trader mapping. Each new order or rejection is synced before the response. Memory mode forgets all state and request IDs on restart.

See the [REST and WebSocket contract](gateway/API.md) for account isolation, exact wire types, errors, retries, recovery and feed reconstruction. [Measured API performance](benchmarks/README.md#phase-5-loopback-gateway) is separate from the core baseline.

## Run the CLI

From the repository root on the development Mac, load the existing Rust installation if needed.

```sh
source "$HOME/.cargo/env"
cargo build --offline --locked --release
target/release/exchange --multi < examples/multi.txt
```

For interactive trading run `target/release/exchange --multi`. Input is case sensitive, one command per line. Press Control-D to exit. Plain `exchange` runs the original matching-only harness. `--funded` runs a single funded SIM book. `--multi` runs three funded books with one cash pool.

### Multi-instrument commands

| Command | Effect |
|---|---|
| `INSTRUMENTS` | List synthetic instruments and tick values. |
| `CREATE 1 20000` | Open an account with ₹200 cash. |
| `CREATE 2 0 ALPHA 3 1800 BETA 2 700` | Seed 3 ALPHA and 2 BETA. Each optional group is symbol, units, opening cost per unit in ticks. |
| `START` | Seal all starting allocations. |
| `LIMIT ALPHA 1 BUY 1 2000` | Lock ₹100 on ALPHA. SELL requires available inventory. |
| `CANCEL ALPHA 1 1` | Cancel trader 1's live order #1. |
| `MARKET BETA 2 SELL 1` | Sell up to one unit immediately. |
| `MARKET BETA 1 BUY 1 8000` | Buy up to one unit with an ₹80 spending ceiling. |
| `BOOK ALPHA`, `HISTORY BETA` | Inspect a book or its chronological executions. |
| `ACCOUNT 1`, `PORTFOLIO` | Inspect one account or all accounts. |

Trading IDs start at 1, are shared across symbols and include rejected trading requests. Setup and inspection do not consume them. Monetary amounts are integer paise, prices are positive whole ticks and each lot is one unit. Cash and units in the output are available amounts. Add their held counterparts for total ownership. Missing marks show NA.

### Save, check and continue

```sh
target/release/exchange --multi --record target/demo.log < examples/multi.txt
target/release/exchange --replay target/demo.log
printf 'PORTFOLIO\n' | target/release/exchange --resume target/demo.log
```

Use a new filename for each recording. The mode is stored in the header. Compare the state and chain printed on stderr at the same record count. Check replay's exit status before relying on the result. Resume can truncate an incomplete final record. See [durability limits](LEARNING.md#durability-boundary) before retrying an interrupted command.

## Verify

```sh
cargo build --locked --offline
cargo build --locked --offline --release
cargo test --locked --offline --manifest-path gateway/Cargo.toml
cargo test --locked --offline --release --manifest-path gateway/Cargo.toml
cargo build --locked --offline --release --manifest-path gateway/Cargo.toml
python3 gateway/verify.py
python3 gateway/verify_agents.py
python3 gateway/verify_release.py
(cd terminal && npm run build && npm test && node backlog-check.mjs)
cargo test --locked --offline
cargo test --locked --offline --release
python3 tests/verify.py
python3 tests/verify_funded.py
python3 tests/replay.py
python3 tests/verify_multi.py
python3 tests/generated.py
python3 tests/generated_funded.py
python3 tests/replay.py --campaign
python3 tests/verify_multi.py --campaign
```

The release checks use isolated loopback servers. The burst and slow-reader probes depend on OS limits, socket buffers and timing. Use a host allowing more than 200 simultaneous open files. Chrome regenerates screenshots, so use a disposable checkout.

The last four commands each check 100,000 requests. Run a particular multi-instrument seed with `python3 tests/verify_multi.py --seed 2000`. Add `--emit` to print its CLI stream.

- [Measured performance and reproduction](benchmarks/README.md)
- [Learning journal and financial rules](LEARNING.md)
- [Milestones and acceptance evidence](ROADMAP.md)
- [Long-term plan](PROJECT_PLAN.md)
