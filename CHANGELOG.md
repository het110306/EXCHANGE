# Changelog

## V1 · Release candidate · Unreleased

### Exchange and accounts

- Deterministic price-time matching for synthetic ALPHA, BETA and GAMMA with limit orders, budgeted market buys, market sells, cancellations, partial fills and incoming self-trade prevention.
- Shared cash, per-instrument reservations, FIFO cost basis, atomic funded execution, last-trade marks and realized and unrealized P&L.
- Versioned checksummed CLI and manual gateway journals, replay verification and interrupted tail recovery.

### Access and research

- Authenticated local REST, sequenced WebSocket snapshots and updates, request deduplication, bounded admission and health metrics.
- Six terminal workspaces, execution-count OHLCV, depth and observed liquidity, overlays, order controls and portfolio views.
- Six funded agent families, seeded scheduling, six stress scenarios, control and treatment pairs, exports and three documented studies.

### Audit corrections

- Preserve the original order and retry control after uncertain acknowledgements, navigation and admission failures.
- Limit queued browser messages, clear stale scheduled paints and prevent overlapping health polls.
- Reject journal commands that replay cannot decode. Reject repeated starts for the active pair ID and ambiguous reset requests.
- Refuse to overwrite existing study archives. Validate paired arm counts, seeds, design and result dimensions. Recompute all published intervals in a separate read-only check.

### Compatibility

The existing V1 journal schema and trading rules are unchanged. Pass a fresh experiment ID when restarting. Batch generation now defaults to a new research/local-runs.gz file and fails if the destination exists. See [release gates](RELEASE.md) before distribution.
