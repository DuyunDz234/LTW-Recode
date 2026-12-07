/*
 * Differential-test oracle for tinywrapper/string_utils.c and env.c.
 * Reads case lines from stdin, runs them through the ORIGINAL C sources and
 * prints machine-readable results; the output is committed as a golden file
 * that the Rust port must reproduce (ltw/src/main/rust/tests/).
 *
 * Case syntax (fields separated by '|', "\\n" decodes to a newline):
 *   SEP-REPLACE buf|S|D         SEP-aware gl4es_inplace_replace
 *   SIMP-REPLACE buf|S|D        gl4es_inplace_replace_simple
 *   COUNT buf|S                 gl4es_count_string
 *   FIND buf|S                  gl4es_find_string (offset or -1)
 *   COUNTS buf|S                gl4es_countstring_simple
 *   COUNTLINE buf               gl4es_countline
 *   GETLINE buf|num             gl4es_getline (offset)
 *   GETLINEFOR buf|S            gl4es_getline_for
 *   STRNEXT buf|S               gl4es_str_next (offset)
 *   NEXTSTR buf                 gl4es_next_str (offset)
 *   NEXTBLANK buf               gl4es_next_blank (offset)
 *   NEXTLINE buf                gl4es_next_line (offset)
 *   PREVSTR buf|pos             gl4es_prev_str (offset)
 *   GETNEXTSTR buf              gl4es_get_next_str
 *   REPLBYIDX buf|start|end|repl
 *   INSBYIDX buf|pos|ins
 *   INPLACEINSERT buf|S
 *   APPEND buf|S
 *   ISDIGIT c
 *   ISVALIDFN c
 *   ENV name|value              setenv then istrue/istrue_d(0)/istrue_d(1)
 *   ENVUNSET name               unsetenv then same three probes
 *
 * Output per case: <index>\t<field1>\t<field2>...
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdbool.h>

#include "string_utils.h"
#include "env.h"

#define MAXBUF 65536

/* strtok wrapper: missing field decodes to empty string. The fallback must
 * be writable because decode() edits fields in place. */
static char g_empty[1] = "";
static char *field(char *s) {
    char *t = strtok(NULL, "|");
    (void)s;
    return t ? t : g_empty;
}

static char *dupcase(const char *src, int *size) {
    size_t len = strlen(src);
    char *p = malloc(len + 16);
    memcpy(p, src, len + 1);
    *size = (int)(len + 16);
    return p;
}

/* decode "\\n" (two chars) into a real newline, in place, returns new len */
static int decode(char *s) {
    char *o = s;
    while (*s) {
        if (s[0] == '\\' && s[1] == 'n') { *o++ = '\n'; s += 2; }
        else *o++ = *s++;
    }
    *o = 0;
    return (int)(o - s);
}

static void encode_print(const char *s) {
    for (; *s; s++) {
        if (*s == '\n') printf("\\n");
        else if (*s == '\t') printf("\\t");
        else putchar(*s);
    }
}

static void print_ptr(char *base, char *p) {
    printf("%ld", p ? (long)(p - base) : -1L);
}

int main(void) {
    char line[MAXBUF];
    int idx = 0;
    while (fgets(line, sizeof(line), stdin)) {
        line[strcspn(line, "\r\n")] = 0;
        char *op = strtok(line, " ");
        if (!op) continue;
        char *rest = op + strlen(op) + 1;
        if (*rest == '\0') rest = g_empty;
        printf("%d\t", idx++);
        if (!strcmp(op, "SEP-REPLACE") || !strcmp(op, "SIMP-REPLACE")) {
            char *f1 = field(rest);
            char *f2 = field(rest);
            char *f3 = field(rest);
            decode(f1); decode(f2); decode(f3);
            int size;
            char *buf = dupcase(f1, &size);
            char *r = !strcmp(op, "SEP-REPLACE")
                ? gl4es_inplace_replace(buf, &size, f2, f3)
                : gl4es_inplace_replace_simple(buf, &size, f2, f3);
            encode_print(r ? r : "<NULL>");
            printf("\t%d\n", size);
            free(r ? r : buf);
        } else if (!strcmp(op, "COUNT") || !strcmp(op, "COUNTS")) {
            char *f1 = field(rest);
            char *f2 = field(rest);
            decode(f1); decode(f2);
            int n = !strcmp(op, "COUNT")
                ? gl4es_count_string(f1, f2)
                : gl4es_countstring_simple(f1, f2);
            printf("%d\n", n);
        } else if (!strcmp(op, "FIND")) {
            char *f1 = field(rest);
            char *f2 = field(rest);
            decode(f1); decode(f2);
            const char *p = gl4es_find_string(f1, f2);
            printf("%ld\n", p ? (long)(p - f1) : -1L);
        } else if (!strcmp(op, "COUNTLINE")) {
            decode(rest);
            printf("%d\n", gl4es_countline(rest));
        } else if (!strcmp(op, "GETLINE")) {
            char *f1 = field(rest);
            int num = atoi(field(rest));
            decode(f1);
            char *p = gl4es_getline(f1, num);
            print_ptr(f1, p);
            printf("\n");
        } else if (!strcmp(op, "GETLINEFOR")) {
            char *f1 = field(rest);
            char *f2 = field(rest);
            decode(f1); decode(f2);
            printf("%d\n", gl4es_getline_for(f1, f2));
        } else if (!strcmp(op, "STRNEXT")) {
            char *f1 = field(rest);
            char *f2 = field(rest);
            decode(f1); decode(f2);
            char *p = gl4es_str_next(f1, f2);
            print_ptr(f1, p);
            printf("\n");
        } else if (!strcmp(op, "NEXTSTR") || !strcmp(op, "NEXTBLANK") || !strcmp(op, "NEXTLINE")) {
            char *f1 = rest;
            decode(f1);
            char *p = !strcmp(op, "NEXTSTR") ? gl4es_next_str(f1)
                    : !strcmp(op, "NEXTBLANK") ? gl4es_next_blank(f1)
                    : gl4es_next_line(f1);
            print_ptr(f1, p);
            printf("\n");
        } else if (!strcmp(op, "PREVSTR")) {
            char *f1 = field(rest);
            long pos = atol(field(rest));
            decode(f1);
            char *p = gl4es_prev_str(f1, f1 + pos);
            print_ptr(f1, p);
            printf("\n");
        } else if (!strcmp(op, "GETNEXTSTR")) {
            char *f1 = rest;
            decode(f1);
            encode_print(gl4es_get_next_str(f1));
            printf("\n");
        } else if (!strcmp(op, "REPLBYIDX")) {
            char *f1 = field(rest);
            int start = atoi(field(rest));
            int end = atoi(field(rest));
            char *repl = field(rest);
            decode(f1); decode(repl);
            int size;
            char *buf = dupcase(f1, &size);
            char *r = InplaceReplaceByIndex(buf, &size, start, end, repl);
            encode_print(r ? r : "<NULL>");
            printf("\t%d\n", size);
            free(r ? r : buf);
        } else if (!strcmp(op, "INSBYIDX")) {
            char *f1 = field(rest);
            int pos = atoi(field(rest));
            char *ins = field(rest);
            decode(f1); decode(ins);
            int size;
            char *buf = dupcase(f1, &size);
            char *r = InplaceInsertByIndex(buf, &size, pos, ins);
            encode_print(r ? r : "<NULL>");
            printf("\t%d\n", size);
            free(r ? r : buf);
        } else if (!strcmp(op, "INPLACEINSERT")) {
            char *f1 = field(rest);
            char *f2 = field(rest);
            decode(f1); decode(f2);
            int size;
            char *buf = dupcase(f1, &size);
            char *r = gl4es_inplace_insert(buf + 2, f2, buf, &size);
            encode_print(r ? r : "<NULL>");
            printf("\t%d\n", size);
            free(r ? r : buf);
        } else if (!strcmp(op, "APPEND")) {
            char *f1 = field(rest);
            char *f2 = field(rest);
            decode(f1); decode(f2);
            int size;
            char *buf = dupcase(f1, &size);
            char *r = gl4es_append(buf, &size, f2);
            encode_print(r ? r : "<NULL>");
            printf("\t%d\n", size);
            free(r ? r : buf);
        } else if (!strcmp(op, "ISDIGIT") || !strcmp(op, "ISVALIDFN")) {
            int r = !strcmp(op, "ISDIGIT")
                ? isDigit(rest[0])
                : isValidFunctionName(rest[0]);
            printf("%d\n", r);
        } else if (!strcmp(op, "ENV") || !strcmp(op, "ENVUNSET")) {
            char *name = strtok(rest, "|");
            char *value;
            if (op[3] == 'U') {
                value = NULL;
            } else {
                value = field(rest);
            }
            if (value) setenv(name, value, 1); else unsetenv(name);
            printf("%d\t%d\t%d\n", env_istrue(name), env_istrue_d(name, false), env_istrue_d(name, true));
        } else {
            printf("<UNKNOWN-OP>\n");
        }
    }
    return 0;
}
