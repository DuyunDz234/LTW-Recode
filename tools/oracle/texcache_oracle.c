/*
 * Differential-test oracle for tinywrapper/texcache.c (original logic kept as
 * tools/oracle/texcache_orig.c). Provides a stubbed current_context and
 * get_textarget_query_param (copied from main.c), runs op lines through the
 * ORIGINAL C sources and prints machine-readable results; the output is
 * committed as a golden file that the Rust port must reproduce.
 *
 * Case syntax (op separated by ' ', fields by '|'):
 *   NOCTX            current_context = NULL
 *   CTX              fresh context with texdesc_map + texbind_map
 *   CTX_NOMAP        fresh context with NULL maps
 *   BIND t tex       texcache_track_binding + print tracked binding
 *   TRACKED t        print texcache_tracked_binding(target)
 *   GET tex lvl c    texcache_get(create=c), prints 1/0 (descriptor presence)
 *   REC tex lvl fmt  texcache_record, prints internalformat|known_format|
 *                    known_depth|depth_type via a fresh texcache_get
 *   FIELDS tex lvl   print descriptor fields via texcache_get(create=0)
 *   INV tex          texcache_invalidate, prints 0
 *
 * Targets/internalformats are decimal GLenum values.
 * Output per case: <index>\t<result>\n
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "egl.h"
#include "texcache.h"
#include "int_hash.h"

thread_local context_t *current_context;

/* Copied verbatim from main.c (INTERNAL there, not linked in this oracle). */
GLenum get_textarget_query_param(GLenum target) {
    switch (target) {
        case GL_TEXTURE_2D:
            return GL_TEXTURE_BINDING_2D;
        case GL_TEXTURE_2D_MULTISAMPLE:
            return GL_TEXTURE_BINDING_2D_MULTISAMPLE;
        case GL_TEXTURE_2D_MULTISAMPLE_ARRAY:
            return GL_TEXTURE_BINDING_2D_MULTISAMPLE_ARRAY;
        case GL_TEXTURE_3D:
            return GL_TEXTURE_BINDING_3D;
        case GL_TEXTURE_2D_ARRAY:
            return GL_TEXTURE_BINDING_2D_ARRAY;
        case GL_TEXTURE_CUBE_MAP_NEGATIVE_X:
        case GL_TEXTURE_CUBE_MAP_NEGATIVE_Y:
        case GL_TEXTURE_CUBE_MAP_NEGATIVE_Z:
        case GL_TEXTURE_CUBE_MAP_POSITIVE_X:
        case GL_TEXTURE_CUBE_MAP_POSITIVE_Y:
        case GL_TEXTURE_CUBE_MAP_POSITIVE_Z:
        case GL_TEXTURE_CUBE_MAP:
            return GL_TEXTURE_BINDING_CUBE_MAP;
        case GL_TEXTURE_CUBE_MAP_ARRAY:
            return GL_TEXTURE_BINDING_CUBE_MAP_ARRAY;
        case GL_TEXTURE_BUFFER:
            return GL_TEXTURE_BUFFER_BINDING;
        default:
            return 0;
    }
}

static char g_empty[1] = "";
static char *field(char *s) {
    char *t = strtok(NULL, "|");
    (void)s;
    return t ? t : g_empty;
}

static unsigned long num(char *s) {
    return strtoul(s, NULL, 10);
}

static void new_context(int with_maps) {
    context_t *ctx = calloc(1, sizeof(context_t));
    if (with_maps) {
        ctx->texdesc_map = alloc_intmap_safe();
        ctx->texbind_map = alloc_intmap_safe();
    }
    current_context = ctx;
}

static void print_fields(GLuint texture, GLint level) {
    tex_desc_t *d = texcache_get(texture, level, false);
    if (!d) {
        printf("0");
    } else {
        printf("%d %u %u %u", d->internalformat, d->known_format, d->known_depth,
               d->depth_type);
    }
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
        if (!strcmp(op, "NOCTX")) {
            current_context = NULL;
            printf("0\n");
        } else if (!strcmp(op, "CTX")) {
            new_context(1);
            printf("1\n");
        } else if (!strcmp(op, "CTX_NOMAP")) {
            new_context(0);
            printf("1\n");
        } else if (!strcmp(op, "BIND")) {
            GLenum target = (GLenum)num(field(rest));
            GLuint tex = (GLuint)num(field(rest));
            texcache_track_binding(target, tex);
            printf("%u\n", texcache_tracked_binding(target));
        } else if (!strcmp(op, "TRACKED")) {
            GLenum target = (GLenum)num(field(rest));
            printf("%u\n", texcache_tracked_binding(target));
        } else if (!strcmp(op, "GET")) {
            GLuint tex = (GLuint)num(field(rest));
            GLint lvl = (GLint)num(field(rest));
            int create = (int)num(field(rest));
            printf("%d\n", texcache_get(tex, lvl, create != 0) != NULL);
        } else if (!strcmp(op, "REC")) {
            GLuint tex = (GLuint)num(field(rest));
            GLint lvl = (GLint)num(field(rest));
            GLint fmt = (GLint)num(field(rest));
            texcache_record(tex, lvl, fmt);
            print_fields(tex, lvl);
            printf("\n");
        } else if (!strcmp(op, "FIELDS")) {
            GLuint tex = (GLuint)num(field(rest));
            GLint lvl = (GLint)num(field(rest));
            print_fields(tex, lvl);
            printf("\n");
        } else if (!strcmp(op, "INV")) {
            GLuint tex = (GLuint)num(field(rest));
            texcache_invalidate(tex);
            printf("0\n");
        } else {
            printf("<UNKNOWN-OP>\n");
        }
    }
    return 0;
}
