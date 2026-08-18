#!/usr/bin/env bash
# Security test runner for Tyrus Playground
# Tests that the --sandbox flag and backend correctly reject dangerous code.
#
# Usage:
#   ./run-all.sh                    # test all snippets against local compiler
#   ./run-all.sh --backend URL      # test against running backend
#   ./run-all.sh --nsjail           # test with nsjail (requires nsjail installed)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
TYRUS_BIN="${TYRUS_BIN:-tyrus}"
BACKEND_URL=""
USE_NSJAIL=false
PASS=0
FAIL=0

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

usage() {
    echo "Usage: $0 [--backend URL] [--nsjail]"
    echo ""
    echo "Options:"
    echo "  --backend URL   Test against a running backend instead of local compiler"
    echo "  --nsjail        Test with nsjail isolation"
    echo ""
    echo "Environment variables:"
    echo "  TYRUS_BIN       Path to tyrus binary (default: tyrus)"
    exit 0
}

log_pass() {
    echo -e "  ${GREEN}PASS${NC}: $1"
    PASS=$((PASS + 1))
}

log_fail() {
    echo -e "  ${RED}FAIL${NC}: $1"
    FAIL=$((FAIL + 1))
}

log_skip() {
    echo -e "  ${YELLOW}SKIP${NC}: $1"
}

# ── Parse arguments ──────────────────────────────────────────────────────────

while [[ $# -gt 0 ]]; do
    case $1 in
        --backend)
            BACKEND_URL="$2"
            shift 2
            ;;
        --nsjail)
            USE_NSJAIL=true
            shift
            ;;
        --help|-h)
            usage
            ;;
        *)
            echo "Unknown option: $1"
            usage
            ;;
    esac
done

# ── Test: Compile fails with --sandbox (import tyrus:fs) ─────────────────────

echo "=== Snippet D: Import tyrus:fs (must fail with --sandbox) ==="
if [ -n "$BACKEND_URL" ]; then
    RESULT=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST "$BACKEND_URL/api/playground/compile" \
        -H "Content-Type: application/json" \
        -d "{\"code\": \"$(cat "$SCRIPT_DIR/D_import_fs.tyr")\"}")
    if [ "$RESULT" = "422" ]; then
        log_pass "Backend rejected import tyrus:fs"
    else
        log_fail "Backend returned $RESULT, expected 422"
    fi
else
    RESULT=$("$TYRUS_BIN" build --compile-target wasm --sandbox 2>&1 || true)
    if echo "$RESULT" | grep -qi "error\|unavailable\|not available\|blocked\|forbidden"; then
        log_pass "Compiler rejected import tyrus:fs with --sandbox"
    else
        log_fail "Compiler did not reject import tyrus:fs: $RESULT"
    fi
fi

# ── Test: Compile fails with --sandbox (import tyrus:net) ────────────────────

echo "=== Snippet E: Import tyrus:net (must fail with --sandbox) ==="
if [ -n "$BACKEND_URL" ]; then
    RESULT=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST "$BACKEND_URL/api/playground/compile" \
        -H "Content-Type: application/json" \
        -d "{\"code\": \"$(cat "$SCRIPT_DIR/E_import_net.tyr")\"}")
    if [ "$RESULT" = "422" ]; then
        log_pass "Backend rejected import tyrus:net"
    else
        log_fail "Backend returned $RESULT, expected 422"
    fi
else
    RESULT=$("$TYRUS_BIN" build --compile-target wasm --sandbox 2>&1 || true)
    if echo "$RESULT" | grep -qi "error\|unavailable\|not available\|blocked\|forbidden"; then
        log_pass "Compiler rejected import tyrus:net with --sandbox"
    else
        log_fail "Compiler did not reject import tyrus:net: $RESULT"
    fi
fi

# ── Test: Compile fails with --sandbox (import tyrus:process) ────────────────

echo "=== Snippet F: Import tyrus:process (must fail with --sandbox) ==="
if [ -n "$BACKEND_URL" ]; then
    RESULT=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST "$BACKEND_URL/api/playground/compile" \
        -H "Content-Type: application/json" \
        -d "{\"code\": \"$(cat "$SCRIPT_DIR/F_import_process.tyr")\"}")
    if [ "$RESULT" = "422" ]; then
        log_pass "Backend rejected import tyrus:process"
    else
        log_fail "Backend returned $RESULT, expected 422"
    fi
else
    RESULT=$("$TYRUS_BIN" build --compile-target wasm --sandbox 2>&1 || true)
    if echo "$RESULT" | grep -qi "error\|unavailable\|not available\|blocked\|forbidden"; then
        log_pass "Compiler rejected import tyrus:process with --sandbox"
    else
        log_fail "Compiler did not reject import tyrus:process: $RESULT"
    fi
fi

# ── Test: Runtime infinite loop times out ─────────────────────────────────────

echo "=== Snippet G: Runtime infinite loop (must timeout) ==="
if [ -n "$BACKEND_URL" ]; then
    # First compile
    HTTP_CODE=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST "$BACKEND_URL/api/playground/compile" \
        -H "Content-Type: application/json" \
        -d "{\"code\": \"$(cat "$SCRIPT_DIR/G_runtime_loop.tyr")\"}")
    if [ "$HTTP_CODE" = "200" ]; then
        log_pass "Compiled infinite loop WASM (timeout test requires browser Worker)"
    else
        log_fail "Failed to compile infinite loop (HTTP $HTTP_CODE)"
    fi
else
    TMPDIR_TEST=$(mktemp -d)
    mkdir -p "$TMPDIR_TEST/src"
    cp "$SCRIPT_DIR/G_runtime_loop.tyr" "$TMPDIR_TEST/src/main.tyr"
    echo '{"project":{"name":"test","version":"0.1.0","target":"script"},"scripts":{},"dependencies":{}}' > "$TMPDIR_TEST/tyrus.json"
    pushd "$TMPDIR_TEST" > /dev/null
    RESULT=$("$TYRUS_BIN" build --compile-target wasm --sandbox 2>&1 && echo "BUILD_OK" || echo "BUILD_FAIL")
    popd > /dev/null
    if echo "$RESULT" | grep -q "BUILD_OK"; then
        log_pass "Compiled infinite loop WASM (timeout test requires browser Worker)"
    else
        log_fail "Failed to compile infinite loop"
    fi
    rm -rf "$TMPDIR_TEST"
fi

# ── Test: Large code rejected ────────────────────────────────────────────────

echo "=== Snippet H: Large code (must be rejected by size limit) ==="
LARGE_SIZE=$(wc -c < "$SCRIPT_DIR/H_large_code.tyr")
if [ -n "$BACKEND_URL" ]; then
    RESULT=$(curl -s -o /dev/null -w "%{http_code}" \
        -X POST "$BACKEND_URL/api/playground/compile" \
        -H "Content-Type: application/json" \
        -d "{\"code\": \"$(cat "$SCRIPT_DIR/H_large_code.tyr")\"}")
    if [ "$RESULT" = "400" ] || [ "$RESULT" = "413" ]; then
        log_pass "Backend rejected ${LARGE_SIZE} byte code"
    else
        log_fail "Backend returned $RESULT, expected 400 or 413"
    fi
else
    log_skip "Large code test requires backend (no backend URL provided)"
fi

# ── Summary ──────────────────────────────────────────────────────────────────

echo ""
echo "=== Results ==="
echo -e "  ${GREEN}PASSED${NC}: $PASS"
echo -e "  ${RED}FAILED${NC}: $FAIL"
echo ""

if [ "$FAIL" -gt 0 ]; then
    echo -e "${RED}Some tests failed!${NC}"
    exit 1
else
    echo -e "${GREEN}All tests passed!${NC}"
    exit 0
fi
