#!/bin/sh
# Compare the dynamic symbol table of a built librustltw.so against the
# committed C baseline. Usage: tools/abi_check.sh <path-to.so> [baseline]
set -e
SO="$1"
BASE="${2:-$(dirname "$0")/../docs/rust-port/abi-baseline.txt}"
[ -f "$SO" ] || { echo "abi_check: $SO not found" >&2; exit 2; }
[ -f "$BASE" ] || { echo "abi_check: baseline $BASE not found" >&2; exit 2; }

TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT
nm -D --defined-only "$SO" | awk '{print $NF}' | sort > "$TMP"

# ltw_rust_version is the only symbol allowed to appear in Rust builds.
COMM=$(comm -13 "$BASE" "$TMP" | grep -v '^ltw_rust_version$' || true)
MISS=$(comm -23 "$BASE" "$TMP")
if [ -n "$COMM" ]; then
    echo "abi_check: NEW exported symbols (not in baseline):"
    echo "$COMM"
fi
if [ -n "$MISS" ]; then
    echo "abi_check: MISSING baseline symbols:"
    echo "$MISS"
fi
if [ -n "$COMM" ] || [ -n "$MISS" ]; then
    echo "abi_check: FAILED"
    exit 1
fi
echo "abi_check: OK ($(wc -l < "$TMP") symbols)"
