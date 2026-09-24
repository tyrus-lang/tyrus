# SIMD microbenchmark

This benchmark compares the same scalar array-addition loop in debug and release builds with `simdAdd` in a release build. Each run creates two 4,096-element `i32[]` arrays and performs 1,024 additions, allocating one result array per round. It is a small end-to-end workload, not a universal performance claim.

Build the release compiler and both runtime libraries before running the benchmark:

```sh
cargo build -p tyrus-runtime
cargo build --release -p tyrus-runtime
cargo build --release
benchmarks/simd/measure.sh
```

The script requires Hyperfine. Set `TYRUS_BIN` to use a different Tyrus compiler binary.
