/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 *
 * Phase-3 glue: the texcache logic lives in the Rust core
 * (ltw/src/main/rust/src/texcache.rs); this file keeps the original INTERNAL
 * signatures and owns current_context access, the LTW_NO_TEXSTATE_CACHE flag
 * and get_textarget_query_param. tex_desc_t is allocated and freed only by
 * the Rust side.
 */

#include "texcache.h"
#include "egl.h"
#include "env.h"
#include <stdlib.h>

static bool texcache_enabled = true;

__attribute__((constructor)) static void texcache_init_env() {
    texcache_enabled = !env_istrue("LTW_NO_TEXSTATE_CACHE");
}

// Rust core entry points (hidden, statically linked).
tex_desc_t* ltw_texcache_get(void* texdesc_map, GLuint texture, GLint level, bool create);
void ltw_texcache_invalidate(void* texdesc_map, GLuint texture);
void ltw_texcache_record(void* texdesc_map, GLuint texture, GLint level, GLint internalformat);
GLuint ltw_texcache_tracked_binding(void* texbind_map, GLenum query);

void texcache_track_binding(GLenum target, GLuint texture) {
    if(!current_context) return;
    GLenum query = get_textarget_query_param(target);
    if(!query) return;
    unordered_map_put(current_context->texbind_map, (void*)(uintptr_t)query, (void*)(uintptr_t)texture);
}

GLuint texcache_tracked_binding(GLenum target) {
    if(!current_context) return 0;
    GLenum query = get_textarget_query_param(target);
    if(!query) return 0;
    return ltw_texcache_tracked_binding(current_context->texbind_map, query);
}

tex_desc_t* texcache_get(GLuint texture, GLint level, bool create) {
    if(!texcache_enabled || !current_context) return NULL;
    return ltw_texcache_get(current_context->texdesc_map, texture, level, create);
}

void texcache_invalidate(GLuint texture) {
    if(!current_context) return;
    ltw_texcache_invalidate(current_context->texdesc_map, texture);
}

void texcache_record(GLuint texture, GLint level, GLint internalformat) {
    if(!texcache_enabled || !current_context) return;
    ltw_texcache_record(current_context->texdesc_map, texture, level, internalformat);
}
