# EXCHANGE

Local, single-writer exchange simulator. All instruments and money are synthetic. No live trading connections, account credentials or external services.

## Run

Rust stable with Cargo and Python 3.9+ for verification. No third-party libraries. From the repository root on the development Mac, load the existing Rust installation if needed.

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

The last four commands each check 100,000 requests. Run a particular multi-instrument seed with `python3 tests/verify_multi.py --seed 2000`. Add `--emit` to print its CLI stream.

- [Measured performance and reproduction](benchmarks/README.md)
- [Learning journal and financial rules](LEARNING.md)
- [Milestones and acceptance evidence](ROADMAP.md)
- [Long-term plan](PROJECT_PLAN.md)
