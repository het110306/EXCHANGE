# EXCHANGE v1.0.0 · Proposed release notes

**Status** · Source release candidate, awaiting owner approval. No tag or release has been published.

EXCHANGE is a local simulated venue for studying price formation, order execution and market stress. The Rust matching engine drives the command line, six-workspace terminal and reproducible experiments. All instruments and funds are synthetic.

## Highlights

- Price-time priority across three independent books with shared cash, pre-trade holds, atomic funded settlement and FIFO cost accounting.
- Local REST and WebSocket access with client request IDs, sequence recovery and optional synced recording for manual sessions.
- Trading, Portfolio, Microstructure, System, Agents and Lab workspaces. Monitor quotes, execution bars, inventory and order-level outcomes.
- Six agent families and six stress interventions. Compare isolated control and treatment venues for up to 100 agents and 10,000 turns per arm.
- Three [research studies](research/README.md) with raw data and independent verification. In the breaker comparison, mean ALPHA drawdown fell from 5.56% to 3.20% while mean traded volume fell from 233.8 to 196.2 lots. These are outcomes of the specified synthetic model.

## Getting started

Follow the [local launch guide](README.md#launch). Use the printed loopback address and private temporary credentials. Press **6** and run the circuit-breaker preset with seed 1 to compare both markets. Press **5** to run a separate shared simulation with manual trading.

The [release checks](RELEASE.md) cover live retries, backpressure, snapshot recovery and full experiment reproduction. [Benchmark results](benchmarks/README.md) distinguish engine timing from serial loopback latency and durable acknowledgements.

## Compatibility and limitations

The project release label is independent of internal package versions. Journal format V1 and the gateway v1 wire contract remain compatible. Restart an experiment with a fresh ID. Batch output requires a new file. A new memory session forgets prior request IDs.

Use only on a trusted workstation. Keep credentials private. Manual histories grow, transaction rollback copies state, and experimental results must be exported before reset. The model does not estimate real exchange behavior or validate a trading strategy.

Original code is [MIT licensed](LICENSE). See [third-party terms](DEPENDENCIES.md) before bundling dependencies.
