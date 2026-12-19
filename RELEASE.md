# EXCHANGE V1 · Release checklist

**Decision on 19 December 2026 — Hold publication.** The local research candidate passed the offline gates below. Remaining work includes live transport verification, current dependency advisories, license choice and owner approval. No public release or tag was made. This is a simulator for a trusted local workstation.

## Evidence

The reviewed implementation is at 4f77f81, including fixes from 0e34b43. Documentation and screenshots are separate. Checks used Apple Silicon, Rust 1.100.1, Python 3.9.6, Node 24.20.0, npm 11.19.0 and existing Chrome.

- [x] Fresh local clone without copied build directories. Restored 25 npm packages with offline npm ci, scripts disabled. Compiled both Cargo packages with locked offline dependencies. Ran the multi-asset CLI and checked the worked example in the interview guide. This verifies a populated cache, not a cold registry download.
- [x] Core Rust 39 passed in debug and 39 in release. Gateway 12 regular tests per profile plus three separately executed release experiments. No failures. Historical Phase 7 results agreed on all 60 inventory rows.
- [x] Python 19 fixed tests, 100,000 matching commands, 100,000 funded commands, 100,000 journal requests and 100,000 multi-instrument requests. These are four separate campaigns. See [commands](RUNBOOK.md#verify).
- [x] Strict TypeScript and Vite production build. JavaScript 894.85 kB minified and 298.40 kB gzip, with the bundle-size warning. 23 calculation and feed assertions passed.
- [x] Offline Chrome smoke test of the production bundle at 1440 × 900 and 1280 × 800, all six workspaces. Temporary adapters in a disposable clone supplied Rust-generated step-1516 state and archived breaker observations, simulated a lost reply and queue refusal, and exercised retry after switching symbols. LAB JSON matched the seed-1 rows and results, and the downloaded CSV matched the serializer. The first harness omitted the HTML doctype and reported setup overflow. Repeating with production document mode and body margins passed all 12 layout checks. This fixture check does not test sockets, authentication or server startup.
- [x] Statistical verification with `python3 research/check_release.py`. Recomputed marks, portfolio value, trade statistics, group sums, matched seed designs and 54 summary rows, including percentile intervals using individual uniform draws. Running audit.py reproduced both CSV files unchanged. In a disposable clone a temporary Rust test replayed 180 designs directly through crisis::run in 100-turn blocks. Every observation, event and final agent row matched. TypeScript reductions matched all 360 results. Offline batch serialization from recorded blocks reproduced the compressed archive exactly and refused a second write. See [live reproduction commands](research/README.md).
- [x] Recomputed historical core, CLI and HTTP benchmark medians from the raw CSVs. These are historical workload-specific timings. Throughput and latency do not generalize to concurrent open-loop load.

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
- [x] Reviewed the initial 25 commits, 241 reachable file blobs, commit messages, author email domains, paths, compressed research records and screenshot metadata. Pattern checks covered common key prefixes, private keys, 48-hex demo tokens, credential assignments, email and absolute home paths. No credential or private contact match surfaced. Git retains an author name and GitHub noreply identity. The scan is heuristic, excludes unreachable objects and cannot prove the absence of secrets embedded in images. Confirm author attribution before public use.
- [x] Build products, node_modules and private logs are ignored. The historical journal fixture is explicitly preserved. The research archive and selected screenshots are intentional.
- [x] [Dependency inventory](DEPENDENCIES.md) from both lockfiles. All 75 cached Cargo archives matched their locked SHA-256 hashes. All 75 npm package entries have integrity fields and use the public npm registry. Offline npm ci checked applicable packages. These checks cannot establish current vulnerability status.

**License recommendation for owner review.** Consider MIT for the original code if the aim is straightforward reuse, modification and commercial adoption with notice retention and a warranty disclaimer. It has no express patent grant. Review Apache-2.0 instead if an explicit patent grant matters. Confirm rights to the data and screenshots separately and preserve third-party terms. No project license has been selected or applied. This is a licensing recommendation for review, not legal advice.

## Before a public release

- [ ] With localhost permission, repeat the launcher login, gateway/verify.py, gateway/verify_agents.py and terminal npm test from a fresh clone. Check live reconnect, authentication, concurrent orders, retries, interruption recovery and both export formats. Run the campaign through HTTP and compare the archive. Earlier Phase 8 passes predate audit changes.
- [ ] With external permission, run npm audit including dev dependencies and check both Cargo lockfiles against current Rust advisories. cargo-audit and gitleaks were unavailable locally. Triage findings and rerun affected checks. Verify fresh registry installation.
- [ ] Confirm Git attribution, perform a final secret scan, approve a project license and prepare notices for any distributed binaries.
- [ ] Owner reviews the candidate, documentation, data size and credentials policy, then separately authorizes any release actions.

## Suggested GitHub metadata

**Description**

Local Rust exchange simulator with price-time matching, funded settlement, a React workstation and reproducible market microstructure experiments.

**Topics**

`rust` `limit-order-book` `matching-engine` `market-microstructure` `computational-finance` `agent-based-modeling` `market-simulation` `quantitative-finance` `websocket` `typescript` `react`
