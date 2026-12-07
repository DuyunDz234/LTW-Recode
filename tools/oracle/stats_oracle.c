/*
 * Differential-test oracle for tinywrapper/stats.c (compiled with
 * -Dclock_gettime=ltw_oracle_clock_gettime so frame times are scripted).
 * Runs op lines through the ORIGINAL C sources; gen_golden.sh concatenates
 * runs with different LTW_STATS* environments (constructor output included)
 * into one golden file that the Rust port must reproduce.
 *
 * Case syntax (op separated by ' ', fields by '|'):
 *   ENABLED     print ltw_stats_enabled() and ltw_glerror_watch()
 *   DRAW n      ltw_stats_count_draw(n)
 *   UPLOAD b    ltw_stats_count_upload(b)
 *   RALLOC | RWAIT | RFALL | TCHIT | TCMISS | DBSAVE
 *   GLERR e     ltw_stats_gl_error(e)
 *   FRAME t     scripted clock = t ns, then ltw_stats_frame()
 *
 * Counting ops print 0; the stats summary prints itself when a window closes.
 * Output per case: <index>\t<result>\n
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "stats.h"

static long long g_next_ns;
int ltw_oracle_clock_gettime(clockid_t clk, struct timespec *ts) {
    (void)clk;
    ts->tv_sec = (time_t)(g_next_ns / 1000000000LL);
    ts->tv_nsec = (long)(g_next_ns % 1000000000LL);
    return 0;
}

static char g_empty[1] = "";
static char *field(char *s) {
    char *t = strtok(NULL, "|");
    (void)s;
    return t ? t : g_empty;
}

static long long num(char *s) {
    return strtoll(s, NULL, 10);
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
        if (!strcmp(op, "ENABLED")) {
            printf("%d %d\n", ltw_stats_enabled(), ltw_glerror_watch());
        } else if (!strcmp(op, "DRAW")) {
            ltw_stats_count_draw((GLsizei)num(field(rest)));
            printf("0\n");
        } else if (!strcmp(op, "UPLOAD")) {
            ltw_stats_count_upload(num(field(rest)));
            printf("0\n");
        } else if (!strcmp(op, "RALLOC")) {
            ltw_stats_count_ring_alloc();
            printf("0\n");
        } else if (!strcmp(op, "RWAIT")) {
            ltw_stats_count_ring_wait();
            printf("0\n");
        } else if (!strcmp(op, "RFALL")) {
            ltw_stats_count_ring_fallback();
            printf("0\n");
        } else if (!strcmp(op, "TCHIT")) {
            ltw_stats_count_texcache_hit();
            printf("0\n");
        } else if (!strcmp(op, "TCMISS")) {
            ltw_stats_count_texcache_miss();
            printf("0\n");
        } else if (!strcmp(op, "DBSAVE")) {
            ltw_stats_count_drawbuffers_saved();
            printf("0\n");
        } else if (!strcmp(op, "GLERR")) {
            ltw_stats_gl_error((GLenum)num(field(rest)));
            printf("0\n");
        } else if (!strcmp(op, "FRAME")) {
            g_next_ns = num(field(rest));
            ltw_stats_frame();
            printf("0\n");
        } else {
            printf("<UNKNOWN-OP>\n");
        }
    }
    return 0;
}
