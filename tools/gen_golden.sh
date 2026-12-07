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
gcc -Dclock_gettime=ltw_oracle_clock_gettime -I ltw/src/main/tinywrapper \
    tools/oracle/stats_oracle.c \
    ltw/src/main/tinywrapper/stats.c \
    ltw/src/main/tinywrapper/env.c \
    -o /tmp/ltw_oracle_stats 2>/dev/null
stats_run() {
    env -u LTW_STATS -u LTW_GLERROR_WATCH -u LTW_STATS_INTERVAL "$@" \
        /tmp/ltw_oracle_stats < tools/oracle/stats_cases.txt >> "$FIX/stats.golden"
}
: > "$FIX/stats.golden"
stats_run
stats_run LTW_STATS=1
stats_run LTW_STATS=1 LTW_STATS_INTERVAL=0
stats_run LTW_STATS=1 LTW_STATS_INTERVAL=abc
stats_run LTW_STATS=1 LTW_STATS_INTERVAL=1
stats_run LTW_STATS=1 LTW_STATS_INTERVAL=3601
stats_run LTW_STATS=1 LTW_STATS_INTERVAL=3600
stats_run LTW_STATS=1 LTW_STATS_INTERVAL=12abc
stats_run LTW_GLERROR_WATCH=1
echo "golden regenerated: $FIX/stats.golden ($(wc -l < "$FIX/stats.golden") lines)"
