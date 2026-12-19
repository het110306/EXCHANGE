# EXCHANGE V1 · Release checklist

**Decision on 19 December 2026 — Ready for owner review of the source release.** Offline and live gates passed. Publication requires separate owner approval. No public release or tag was made. This is a simulator for a trusted local workstation.

## Evidence

Live verification started from a clean local clone of 17bc6a5, which includes the audited implementation at 4f77f81 and fixes from 0e34b43. The release changes add test coverage, license metadata and documentation. No dependency versions or trading code changed. Checks used Apple Silicon, Rust 1.100.1, Python 3.9.6, Node 24.20.0, npm 11.19.0 and existing Chrome.

- [x] Fresh local clone without copied build directories. Restored 25 npm packages with offline npm ci, scripts disabled. Compiled both Cargo packages with locked offline dependencies. Ran the multi-asset CLI and checked the worked example in the interview guide. This verifies a populated cache, not a cold registry download.
- [x] Core Rust 39 passed in debug and 39 in release. Gateway 12 regular tests per profile plus three separately executed release experiments. No failures. Historical Phase 7 results agreed on all 60 inventory rows.
- [x] Python 19 fixed tests, 100,000 matching commands, 100,000 funded commands, 100,000 journal requests and 100,000 multi-instrument requests. These are four separate campaigns. See [commands](RUNBOOK.md#verify).
- [x] Strict TypeScript and Vite production build. JavaScript 894.85 kB minified and 298.40 kB gzip, with the bundle-size warning. 23 calculation and feed assertions passed.
- [x] Offline Chrome smoke test of the production bundle at 1440 × 900 and 1280 × 800, all six workspaces. Temporary adapters in a disposable clone supplied Rust-generated step-1516 state and archived breaker observations, simulated a lost reply and queue refusal, and exercised retry after switching symbols. LAB JSON matched the seed-1 rows and results, and the downloaded CSV matched the serializer. The first harness omitted the HTML doctype and reported setup overflow. Repeating with production document mode and body margins passed all 12 layout checks. This fixture check does not test sockets, authentication or server startup.
- [x] Statistical verification with `python3 research/check_release.py`. Recomputed marks, portfolio value, trade statistics, group sums, matched seed designs and 54 summary rows, including percentile intervals using individual uniform draws. Running audit.py reproduced both CSV files unchanged. In a disposable clone a temporary Rust test replayed 180 designs directly through crisis::run in 100-turn blocks. Every observation, event and final agent row matched. TypeScript reductions matched all 360 results. Offline batch serialization from recorded blocks reproduced the compressed archive exactly and refused a second write. See [live reproduction commands](research/README.md).
- [x] Recomputed historical core, CLI and HTTP benchmark medians from the raw CSVs. These are historical workload-specific timings. Throughput and latency do not generalize to concurrent open-loop load.

## Live verification · 19 December 2026

- [x] Clean local checkout with the documented offline cache option. Built the locked release gateway and production terminal. Verified npm start, private two-token login and the CLI walkthrough. Rebuilt after license metadata changes. No cold registry fetch was attempted under the advisory and license-only external access scope.
- [x] Eight HTTP and WebSocket gateway cases plus three AGENTS integration cases passed. Covered simultaneous duplicate orders, cross-symbol risk, isolation, malformed wire data, lost HTTP acknowledgement followed by durable restart, torn-tail recovery, gap handling and manual trading.
- [x] All three existing Chrome workflows passed, including all six workspaces at 1440 × 900 and 1280 × 800. The trading test dropped the first acknowledgement after server execution, switched symbols, injected a busy retry, then obtained the original receipt at sequence 1494. The separate live saturation test below exercised actual HTTP 429 responses.
- [x] Three additional [release probes](gateway/verify_release.py) passed. A 192-request durable burst admitted 129 orders and refused 63, consistent with one executing job and 128 waiting slots. Refused requests consumed no sequence and a successful retry deduplicated. A stalled subscriber saw a gap, reconstructed the exact REST snapshot after 420 orders, then received sequence 421. Twelve requests raced on one LAB cursor. One succeeded and eleven received Busy. A second token advanced independently. Repeated starts and invalid resets were refused. Burst counts are host-dependent.
- [x] The [Chrome backlog test](terminal/backlog-check.mjs) held the first history fetch during real WebSocket traffic. It retained the snapshot plus 511 updates, disconnected on frame 513 and synchronized with a new snapshot at sequence 512. The initial test selector matched two loading labels. Scoping it to the loading panel fixed the test without changing the application.
- [x] Replayed all 180 pairs over authenticated loopback HTTP. The repeat gzip archive matched the committed archive byte for byte. Both the 360-arm statistical audit and the 18 additional validation arms passed. Chrome checked LAB JSON and CSV downloads.
- [x] Verified all local Markdown paths and anchors. Six distinct README PNGs decoded at 1440 × 900. The installed VS Code Mermaid renderer parsed the architecture block and generated an SVG with 13 nodes and 14 directed edges in Chrome. No external rendering service was used.
- [x] README labels single-book microbenchmarks, the clock resolution limit, serial HTTP acknowledgements and the two-arm simulation timer separately. No end-to-end capacity is inferred from matching throughput.

See [verification commands](RUNBOOK.md#verify) and [campaign instructions](research/README.md#reproduce).

## Engineering review

| Area | Evidence and residual risk |
|---|---|
| Price-time priority | Best opposing price, front-only fill, ordered cancellation and maker pricing. An incoming self-cross expires its remainder. Cancellation searches the selected FIFO. |
| Settlement | Staged mutation, exact reserves and FIFO disposal. Reconciliation sums cash and each inventory, compares live commitments and checks cost accounting. The global sequence advances on an engine rejection. |
| Numeric bounds | u32 prices and lots, tick ≤ 10 paise, u64 aggregate units per asset, opening cash capped at 2¹²⁶. At most three marked assets add less than 2¹⁰¹ paise. Realized accumulation is checked. Release overflow checks stay enabled. Browser money uses decimal strings and BigInt. |
| Failure and replay | The writer fails closed on journal I/O errors. Rejecting blank and multiline requests before appending closes a public API mismatch. Resume may truncate an unterminated tail. A valid prefix cannot establish that an entire suffix was retained. No authenticated storage or checkpoint compaction. |
| Ordering and retries | One mutable writer per venue. Accepted work can outlive a dropped connection. Deduplication is scoped by trader and request ID. Lost replies must be retried in the same session. Agent controls lack general idempotency. |
| Feeds | Snapshot and subscription share a writer job. Absolute level updates require consecutive sequence numbers. Browser backlog now caps at 512 pending messages. Global IDs and activity can be observed by other authenticated participants. |
| Simulation | Only the current book, prior executions and present account state enter decisions. Common intervention draws depend on seed and turn. The ordinary strategy consumes its random draws even on overridden decisions. Different observations can lead to different actions. SplitMix draws use modulo reduction with small bias. No evidence of forward prices being supplied to a strategy. |
| Research | Withdrawal is deterministic by maker ID, panic is a shared conditional sell propensity, contagion uses a synthetic cash buffer and breaker admission changes opportunity counts. Treat all as model assumptions. The same 30 seeds recur. No multiple-testing adjustment. Censored waits remain missing for uncapped recovery. Interpret spread alongside missing quotes and inaccessible halted depth. |
| Resources | 128 queued main jobs, 64 feed events per account, 100-turn research blocks and 10,000-turn caps. Full state cloning, cumulative trade scans, browser tape history, manual receipt retention, client counts and journal replay remain scaling limits. Avoid untrusted input files. |

## Security, privacy and licensing

- [x] Inspected localhost bindings in the gateway, launcher and Vite configuration. No public listener by default. Bearer-derived trader identity, private snapshots, separate experiment slots and first-frame WebSocket login. Both tokens grant shared AGENTS control. The launcher prints both secrets and the browser holds both in memory. Keep console output private, avoid remote forwarding and never treat the demo as multi-tenant infrastructure.
- [x] Reviewed the 29 pre-release commits, 267 reachable file blobs and candidate working files, commit messages, author email domains, paths, compressed research records and screenshot metadata. Pattern checks covered common key prefixes, private keys, 48-hex demo tokens, credential assignments, email and absolute home paths. No credential or private contact match surfaced. Git retains an author name and GitHub noreply identity. The scan is heuristic, excludes unreachable objects and cannot prove the absence of secrets embedded in images. The Git author and committer handle is het110306 across these commits.
- [x] Build products, node_modules and private logs are ignored. The historical journal fixture is explicitly preserved. The research archive and selected screenshots are intentional.
- [x] [Dependency inventory](DEPENDENCIES.md) from both lockfiles. All 75 cached Cargo archives matched their locked SHA-256 hashes. All 75 npm package entries have integrity fields and use the public npm registry. Offline npm ci checked applicable packages. These checks cannot establish current vulnerability status.

### Dependency advisories

On 19 December 2026, [npm audit](https://docs.npmjs.com/cli/v11/commands/npm-audit/) against registry.npmjs.org reported zero known vulnerabilities across 75 dependency entries, including development and optional packages. The root Cargo lockfile contains only EXCHANGE. Compared all 75 registry entries in the gateway lockfile with the official [RustSec database snapshot](https://github.com/RustSec/advisory-db/tree/5d94d31d658764648610f41b095c1408ac29fa34). The snapshot contained 1,642 crate advisory files. Forty-one records matched 18 locked crate names. Every pinned version matched a patched range.

cargo-audit was unavailable. A local script read advisory package and patched fields, then checked the matching constraints with the SemVer library already bundled with npm. The matching ranges were also inspected directly, including alternative branches and prereleases. No additional tools were installed. This is a point-in-time comparison of locked packages. It does not certify application code, future advisories or unrelated toolchains.

| Reviewed advisory family | Applicability |
|---|---|
| [serde_json stack exhaustion](https://rustsec.org/advisories/RUSTSEC-2026-0650.html), RawValue and map-key handling | JSON input reaches the gateway. Locked 1.0.157 includes the relevant fixes at 1.0.156 and 1.0.157. |
| [Tokio interval race](https://rustsec.org/advisories/RUSTSEC-2026-0384.html) and AsyncFd safety | 1.54.2 clears the 1.54.1 and 1.53.3 respective patched thresholds. |
| [bytes reserve overflow](https://rustsec.org/advisories/RUSTSEC-2026-0007.html) | 1.12.2 exceeds the 1.11.1 fix. |
| [rand custom logger](https://rustsec.org/advisories/RUSTSEC-2026-0097.html) | Locked 0.9.5 is on the patched 0.9 branch from 0.9.3. Agent decisions use a separate seeded generator. |

No applicable vulnerability required an upgrade. Repeat checks if the release is delayed or the lockfiles change.

### License and publication

- [x] Applied [MIT](LICENSE) to the original project with the repository author handle. Reviewed permissive license alternatives and cumulative obligations in the [inventory](DEPENDENCIES.md). Dependencies keep their own licenses.
- [x] Checked Git integrity, ignored private artifacts and retained research data, historical fixtures and screenshots. No credential-pattern findings.
- [ ] Owner approves the [proposed v1.0.0 notes](RELEASE_NOTES.md), public attribution and publication. No remote operations are part of verification.
- [ ] If distributing built artifacts in the future, prepare target-specific third-party license and notice bundles. This review covers a source release only.

## Suggested GitHub metadata

**Description**

Local Rust exchange simulator with price-time matching, funded settlement, a React workstation and reproducible market microstructure experiments.

**Topics**

`rust` `limit-order-book` `matching-engine` `market-microstructure` `computational-finance` `agent-based-modeling` `market-simulation` `quantitative-finance` `websocket` `typescript` `react`
