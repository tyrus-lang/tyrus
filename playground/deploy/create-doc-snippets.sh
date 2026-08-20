#!/bin/bash
set -euo pipefail

# Creates permanent playground snippets for documentation examples.
# Requires PLAYGROUND_ADMIN_TOKEN environment variable.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
API_URL="${API_URL:-https://playground.tyruslang.org/api}"
TOKEN="${PLAYGROUND_ADMIN_TOKEN:-}"

if [ -z "$TOKEN" ]; then
    echo "Error: PLAYGROUND_ADMIN_TOKEN environment variable is required."
    echo "Usage: PLAYGROUND_ADMIN_TOKEN=xxx ./create-doc-snippets.sh"
    exit 1
fi

create_snippet() {
    local name="$1"
    local code="$2"

    response=$(curl -s -X POST "$API_URL/playground" \
        -H "Content-Type: application/json" \
        -H "Authorization: Bearer $TOKEN" \
        -d "{\"code\": $(echo "$code" | jq -Rs .), \"permanent\": true}")

    shortId=$(echo "$response" | jq -r '.shortId // empty')

    if [ -n "$shortId" ]; then
        echo "  $name -> /s/$shortId"
    else
        echo "  $name -> FAILED: $response"
    fi
}

echo "Creating permanent documentation snippets..."
echo ""

create_snippet "hello-world" 'function main(): void {
    print("Hello, World!");
}'

create_snippet "fibonacci" 'function fibonacci(n: i32): i32 {
    if n <= 1 { return n; }
    return fibonacci(n - 1) + fibonacci(n - 2);
}

function main(): void {
    print(fibonacci(10));
}'

create_snippet "match-option" 'function main(): void {
    let x = Some(42);
    match x {
        Some(v) => print("Value: {}", v),
        None => print("No value")
    }
}'

create_snippet "loops" 'function main(): void {
    for i in 0..5 {
        print("Iteration: {}", i);
    }

    let mut count = 0;
    while count < 3 {
        print("Count: {}", count);
        count++;
    }
}'

create_snippet "const-immutability" 'const MAX_SIZE: i32 = 100;

function main(): void {
    let x = 42;
    print("x = {}", x);

    const y = 100;
    print("y = {}", y);
    print("MAX_SIZE = {}", MAX_SIZE);
}'

echo ""
echo "Done."
