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
gcc -I ltw/src/main/tinywrapper -I ltw/src/main/tinywrapper/unordered_map \
    tools/oracle/intmap_oracle.c \
    ltw/src/main/tinywrapper/unordered_map/unordered_map.c \
    ltw/src/main/tinywrapper/unordered_map/int_hash.c \
    -o /tmp/ltw_oracle_intmap 2>/dev/null
/tmp/ltw_oracle_intmap < tools/oracle/intmap_cases.txt > "$FIX/intmap.golden"
echo "golden regenerated: $FIX/intmap.golden ($(wc -l < "$FIX/intmap.golden") lines)"
CPATH=${CPATH:-} gcc -I ltw/src/main/tinywrapper -I ltw/src/main/tinywrapper/unordered_map \
    tools/oracle/texcache_oracle.c \
    tools/oracle/texcache_orig.c \
    ltw/src/main/tinywrapper/env.c \
    ltw/src/main/tinywrapper/unordered_map/unordered_map.c \
    ltw/src/main/tinywrapper/unordered_map/int_hash.c \
    -o /tmp/ltw_oracle_texcache 2>/dev/null
/tmp/ltw_oracle_texcache < tools/oracle/texcache_cases.txt > "$FIX/texcache.golden"
echo "golden regenerated: $FIX/texcache.golden ($(wc -l < "$FIX/texcache.golden") lines)"
