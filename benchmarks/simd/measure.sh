#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
tyrus_bin="${TYRUS_BIN:-$repo_root/target/release/tyrus}"
if [[ ! -x "$tyrus_bin" ]]; then
    printf 'Tyrus compiler not found: %s\n' "$tyrus_bin" >&2
    exit 1
fi
if ! command -v hyperfine >/dev/null 2>&1; then
    printf 'hyperfine is required to run this benchmark\n' >&2
    exit 1
fi

benchmark_root="$(mktemp -d "${TMPDIR:-/tmp}/tyrus-simd-benchmark.XXXXXX")"
trap 'rm -rf "$benchmark_root"' EXIT

create_project() {
    local name="$1"
    local source="$2"
    local project="$benchmark_root/$name"
    mkdir -p "$project/src"
    printf '{"project":{"name":"%s","version":"0.1.0","authors":[],"description":"Tyrus SIMD benchmark"},"dependencies":{}}\n' "$name" > "$project/tyrus.json"
    cp "$source" "$project/src/main.tyr"
}

create_project scalar-debug "$repo_root/benchmarks/simd/scalar.tyr"
create_project scalar-release "$repo_root/benchmarks/simd/scalar.tyr"
create_project simd-release "$repo_root/benchmarks/simd/simd.tyr"
(cd "$benchmark_root/scalar-debug" && "$tyrus_bin" build)
(cd "$benchmark_root/scalar-release" && "$tyrus_bin" build --release)
(cd "$benchmark_root/simd-release" && "$tyrus_bin" build --release)

scalar_debug="$benchmark_root/scalar-debug/target/scalar-debug"
scalar_release="$benchmark_root/scalar-release/target/scalar-release"
simd_release="$benchmark_root/simd-release/target/simd-release"
for binary in "$scalar_debug" "$scalar_release" "$simd_release"; do
    output="$("$binary")"
    if [[ "$output" != "3072" ]]; then
        printf 'Unexpected output from %s: %s\n' "$binary" "$output" >&2
        exit 1
    fi
done

hyperfine --shell=none --warmup 5 --runs 20 "$scalar_debug" "$scalar_release" "$simd_release"
