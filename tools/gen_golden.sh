#!/bin/sh
# Regenerate differential-test goldens from the ORIGINAL C sources.
# Run from the repository root: tools/gen_golden.sh
set -e
cd "$(dirname "$0")/.."
FIX=ltw/src/main/rust/tests/fixtures
mkdir -p "$FIX"
gcc -I ltw/src/main/tinywrapper \
    tools/oracle/string_utils_oracle.c \
    ltw/src/main/tinywrapper/string_utils.c \
    ltw/src/main/tinywrapper/env.c \
    -o /tmp/ltw_oracle_string 2>/dev/null
/tmp/ltw_oracle_string < tools/oracle/string_utils_cases.txt > "$FIX/string_utils.golden"
echo "golden regenerated: $FIX/string_utils.golden ($(wc -l < "$FIX/string_utils.golden") lines)"
