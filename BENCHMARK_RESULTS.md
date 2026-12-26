# RFOE Engine — Criterion Benchmark Results (Sub-Step 3.1)

**Date:** 2026-12-26
**Requirement:** A* pathfinding execution time < 2.0s
**Result:** PASSED — all routes complete in under 1ms

## Benchmarks

| Benchmark | Median | Lower Bound | Upper Bound | Iterations |
|---|---|---|---|---|
| route oslo→nyc medium-load synthetic-weather | 628.6 µs | 627.3 µs | 630.0 µs | 10k |
| route oslo→nyc light-load 30kt | 637.8 µs | 635.6 µs | 640.2 µs | 10k |
| route oslo→nyc medium-load 50kt | 640.9 µs | 639.3 µs | 642.5 µs | 10k |
| route rotterdam (~900km) | 103.7 µs | 103.5 µs | 103.8 µs | 50k |
| route nyc (~5900km) | 628.8 µs | 627.2 µs | 630.5 µs | 10k |
| route shanghai (~8400km) | 829.6 µs | 825.8 µs | 834.0 µs | 10k |
| route singapore (~9800km) | 988.2 µs | 987.6 µs | 988.8 µs | 5.1k |
| price_cell calm | 3.03 ns | 3.02 ns | 3.04 ns | 1.6B |
| price_cell rough | 3.73 ns | 3.72 ns | 3.74 ns | 1.3B |
| load_factor | 701 ps | 698.6 ps | 704.3 ps | 7.0B |
| weather_penalty | 542 ps | 540.4 ps | 544.1 ps | 9.1B |

## HTML Reports

Generated per-benchmark under:
`target/criterion/<benchmark-name>/report/index.html`

Key report paths:
- `target/criterion/route oslo-_nyc medium-load synthetic-weather/report/index.html`
- `target/criterion/route various-distances/report/index.html`
- `target/criterion/price_cell calm/report/index.html`
- `target/criterion/load_factor/report/index.html`
- `target/criterion/weather_penalty/report/index.html`

## Conclusion

The A* routing engine is ~2,000× faster than the 2s requirement even on the longest ocean crossing (~9800km Oslo→Singapore at ~988µs). Per-cell pricing is nanosecond-scale, and physics functions are picosecond-scale. The engine is production-ready from a performance standpoint.

## Files Changed

- `crates/rfoe-engine/Cargo.toml` — added `criterion = "0.5"` dev-dependency + `[[bench]]` section
- `crates/rfoe-engine/benches/engine_bench.rs` — new benchmark suite (7 benchmarks)
