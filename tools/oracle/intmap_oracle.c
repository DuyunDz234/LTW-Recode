/*
 * Differential-test oracle for tinywrapper/unordered_map/ (int_hash.c).
 * Reads op lines from stdin, runs them through the ORIGINAL C sources and
 * prints machine-readable results; the output is committed as a golden file
 * that the Rust port must reproduce (ltw/src/main/rust/tests/).
 *
 * Case syntax (op separated by ' ', fields by '|'):
 *   ALLOCS slot        alloc_intmap_safe() into slot
 *   ALLOC slot         alloc_intmap() into slot
 *   PUT slot key val   unordered_map_put, prints old value (0 if NULL)
 *   GET slot key       unordered_map_get, prints value (0 if NULL)
 *   REM slot key       unordered_map_remove, prints old value (0 if NULL)
 *   FREE slot          unordered_map_free
 *
 * Keys/values are unsigned decimal integers cast to (void*)(uintptr_t).
 * Output per case: <index>\t<result>\n
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "int_hash.h"

#define MAXMAPS 16
static unordered_map *maps[MAXMAPS];

/* strtok wrapper: missing field decodes to the empty string. The fallback
 * must stay writable because strtok keeps mutable state. */
static char g_empty[1] = "";
static char *field(char *s) {
    char *t = strtok(NULL, "|");
    (void)s;
    return t ? t : g_empty;
}

static unsigned long long num(char *s) {
    return strtoull(s, NULL, 10);
}

static void *pv(unsigned long long n) {
    return (void *)(uintptr_t)n;
}

static unsigned long long up(void *p) {
    return p ? (unsigned long long)(uintptr_t)p : 0ULL;
}

int main(void) {
    char line[4096];
    int idx = 0;
    while (fgets(line, sizeof(line), stdin)) {
        line[strcspn(line, "\r\n")] = 0;
        char *op = strtok(line, " ");
        if (!op) continue;
        char *rest = op + strlen(op) + 1;
        if (*rest == '\0') rest = g_empty;
        printf("%d\t", idx++);
        if (!strncmp(op, "ALLOC", 5)) {
            int slot = (int)num(field(rest));
            maps[slot] = strstr(op, "SAFE") ? alloc_intmap_safe() : alloc_intmap();
            printf("%d\n", maps[slot] != NULL);
        } else if (!strcmp(op, "PUT")) {
            int slot = (int)num(field(rest));
            unsigned long long k = num(field(rest));
            unsigned long long v = num(field(rest));
            printf("%llu\n", up(unordered_map_put(maps[slot], pv(k), pv(v))));
        } else if (!strcmp(op, "GET")) {
            int slot = (int)num(field(rest));
            unsigned long long k = num(field(rest));
            printf("%llu\n", up(unordered_map_get(maps[slot], pv(k))));
        } else if (!strcmp(op, "REM")) {
            int slot = (int)num(field(rest));
            unsigned long long k = num(field(rest));
            printf("%llu\n", up(unordered_map_remove(maps[slot], pv(k))));
        } else if (!strcmp(op, "FREE")) {
            int slot = (int)num(field(rest));
            unordered_map_free(maps[slot]);
            maps[slot] = NULL;
            printf("0\n");
        } else {
            printf("<UNKNOWN-OP>\n");
        }
    }
    return 0;
}
