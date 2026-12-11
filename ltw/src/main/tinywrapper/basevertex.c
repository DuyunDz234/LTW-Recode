/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 */

#include <GLES3/gl31.h>
#include <stdio.h>
#include "proc.h"
#include "egl.h"
#include "main.h"
#include "stats.h"
#include "streamring.h"
#include "basevertex.h"
#include "env.h"
#include "ltwperf.h"

typedef struct {
    GLuint count;
    GLuint instanceCount;
    GLuint firstIndex;
    GLint baseVertex;
    GLuint reservedMustBeZero;
} indirect_pass_t;

#define BASEVERTEX_RING_CAPACITY (256u * 1024u)
#define LTW_MDI_ARRAYS_MAX 4096u

static bool arrays_mdi_disabled;
static bool indirect_bind_caching = true;

__attribute__((constructor)) static void basevertex_init_env() {
    arrays_mdi_disabled = env_istrue("LTW_NO_MULTIDRAW_INDIRECT_ARRAYS");
    indirect_bind_caching = !env_istrue("LTW_NO_INDIRECT_BIND_CACHING");
}

void basevertex_init(context_t* context) {
    basevertex_renderer_t *renderer = &context->basevertex;
    if(context->drawelementsbasevertex != NULL) {
        printf("LTW: BaseVertex render calls will use the host driver implementation\n");
        return;
    }
    if(!context->es31) {
        printf("LTW: BaseVertex render calls not available: requires OpenGL ES 3.1\n");
        return;
    }
    es3_functions.glGenBuffers(1, &renderer->indirectRenderBuffer);
    GLenum error = es3_functions.glGetError();
    if(error == GL_NO_ERROR) {
        es3_functions.glBindBuffer(GL_DRAW_INDIRECT_BUFFER, renderer->indirectRenderBuffer);
        if(!stream_ring_init(&renderer->ring, GL_DRAW_INDIRECT_BUFFER, BASEVERTEX_RING_CAPACITY)) {
            error = renderer->ring.attempted ? GL_OUT_OF_MEMORY : GL_NO_ERROR;
        }
    }
    if(error != GL_NO_ERROR) {
        printf("LTW: Failed to initialize indirect buffers: %x\n", error);
        return;
    }
    renderer->ready = true;
}

GLint type_bytes(GLenum type) {
    switch (type) {
        case GL_UNSIGNED_BYTE: return 1;
        case GL_UNSIGNED_SHORT: return 2;
        case GL_UNSIGNED_INT: return 4;
        default: return -1;
    }
}

/*
 * Binds the stream ring to GL_DRAW_INDIRECT_BUFFER unless it is already the
 * bound buffer (tracked in renderer->ring_bound, invalidated whenever the
 * application rebinds the target). Skips one glBindBuffer per draw call in
 * the common case where the app itself never uses draw-indirect buffers.
 */
static void ensure_ring_bound(basevertex_renderer_t *renderer) {
    if(indirect_bind_caching && renderer->ring_bound) return;
    es3_functions.glBindBuffer(GL_DRAW_INDIRECT_BUFFER, renderer->ring.buffer);
    renderer->ring_bound = true;
}

/*
 * Restores the app's draw-indirect binding after an LTW submit. When the app
 * had nothing bound (the common case) the ring stays bound so the next draw
 * skips the rebind; the binding is only ever a driver-internal detail that
 * no GL query of the app inspects before rebinding anyway.
 */
static void restore_state(basevertex_renderer_t *renderer) {
    GLuint app_bound = current_context->bound_buffers[get_buffer_index(GL_DRAW_INDIRECT_BUFFER)];
    if(app_bound != 0 || !indirect_bind_caching) {
        es3_functions.glBindBuffer(GL_DRAW_INDIRECT_BUFFER, app_bound);
        renderer->ring_bound = false;
    }
}

static void submit_indirect(basevertex_renderer_t *renderer, GLenum mode, GLenum type, indirect_pass_t *passes, GLsizei drawcount) {
    size_t bytes = sizeof(indirect_pass_t) * (size_t) drawcount;
    size_t offset = stream_ring_alloc(&renderer->ring, bytes);
    if(offset != STREAM_RING_FAILED) {
        ensure_ring_bound(renderer);
        es3_functions.glBufferSubData(GL_DRAW_INDIRECT_BUFFER, (GLintptr) offset, (GLsizeiptr) bytes, passes);
        ltw_stats_count_ring_alloc();
    }else {
        ltw_stats_count_ring_fallback();
        es3_functions.glBindBuffer(GL_DRAW_INDIRECT_BUFFER, renderer->indirectRenderBuffer);
        renderer->ring_bound = false;
        es3_functions.glBufferData(GL_DRAW_INDIRECT_BUFFER, (GLsizeiptr) bytes, passes, GL_STREAM_DRAW);
        offset = 0;
    }
    if(drawcount == 1) {
        es3_functions.glDrawElementsIndirect(mode, type, (const void*) offset);
    }else if(current_context->multidraw_indirect) {
        es3_functions.glMultiDrawElementsIndirectEXT(mode, type, (const void*) offset, drawcount, 0);
    }else for(GLsizei i = 0; i < drawcount; i++) {
        es3_functions.glDrawElementsIndirect(mode, type, (const void*) (offset + sizeof(indirect_pass_t) * (size_t) i));
    }
}

void glDrawElementsBaseVertex(GLenum mode, GLsizei count, GLenum type, const void *indices, GLint basevertex) {
    if(!current_context) return;
    if(current_context->drawelementsbasevertex != NULL) {
        current_context->drawelementsbasevertex(mode, count, type, indices, basevertex);
        ltw_stats_count_draw(1);
        return;
    }
    basevertex_renderer_t *renderer = &current_context->basevertex;
    if(!renderer->ready) return;
    GLuint elementbuffer = ltw_tracked_element_buffer();
    if(elementbuffer == 0) {
        // I am not bothered enough to implement this.
        printf("LTW: Base vertex draws without element buffer are not supported\n");
        return;
    }
    GLint typeBytes = type_bytes(type);
    uintptr_t indicesPointer = (uintptr_t)indices;
    if(indicesPointer % typeBytes != 0) {
        printf("LTW: misaligned base vertex draw not supported\n");
    }
    indirect_pass_t indirect_pass;
    indirect_pass.count = count;
    indirect_pass.firstIndex = indicesPointer / typeBytes;
    indirect_pass.baseVertex = basevertex;
    indirect_pass.instanceCount = 1;
    indirect_pass.reservedMustBeZero = 0;
    submit_indirect(renderer, mode, type, &indirect_pass, 1);
    restore_state(renderer);
    ltw_stats_count_draw(1);
}



void glMultiDrawElementsBaseVertex(GLenum mode,
                                   const GLsizei *count,
                                   GLenum type,
                                   const void * const *indices,
                                   GLsizei drawcount,
                                   const GLint *basevertex) {
    if(!current_context) return;
    if(current_context->drawelementsbasevertex != NULL) {
        for(GLsizei i = 0; i < drawcount; i++) {
            current_context->drawelementsbasevertex(mode, count[i], type, indices[i], basevertex[i]);
        }
        ltw_stats_count_draw(drawcount);
        return;
    }
    basevertex_renderer_t *renderer = &current_context->basevertex;
    if(!renderer->ready) return;
    GLuint elementbuffer = ltw_tracked_element_buffer();
    if(elementbuffer == 0) {
        // I am not bothered enough to implement this.
        printf("LTW: Base vertex draws without element buffer are not supported\n");
        return;
    }
    GLint typeBytes = type_bytes(type);
    indirect_pass_t indirect_passes[drawcount];
    for(GLsizei i = 0; i < drawcount; i++) {
        uintptr_t indicesPointer = (uintptr_t)indices[i];
        if(indicesPointer % typeBytes != 0) {
            printf("LTW: misaligned base vertex draw not supported (draw %i)\n", i);
            return;
        }
        indirect_pass_t* pass = &indirect_passes[i];
        pass->count = count[i];
        pass->firstIndex = indicesPointer / typeBytes;
        pass->baseVertex = basevertex[i];
        pass->instanceCount = 1;
        pass->reservedMustBeZero = 0;
    }
    submit_indirect(renderer, mode, type, indirect_passes, drawcount);
    restore_state(renderer);
    ltw_stats_count_draw(drawcount);
}

/*
 * Batches a glMultiDrawArrays call into a single glMultiDrawArraysIndirectEXT
 * command submission through the shared draw-indirect stream ring, when the
 * driver exposes the EXT and the basevertex renderer is available.
 * Returns the number of primitive draws submitted (>= 0), or -1 when the
 * caller must replay the batch with the per-draw loop.
 */
GLsizei ltw_submit_arrays_indirect(GLenum mode, const GLint *first, const GLsizei *count, GLsizei drawcount) {
    if(!current_context) return -1;
    if(current_context->drawelementsbasevertex != NULL) return -1;
    basevertex_renderer_t *renderer = &current_context->basevertex;
    if(!renderer->ready || !current_context->multidraw_indirect) return -1;
    if(arrays_mdi_disabled) return -1;
    if(drawcount <= 0) return 0;
    if((uint32_t) drawcount > LTW_MDI_ARRAYS_MAX) return -1;
    ltwperf_arrays_command_t commands[drawcount];
    int32_t built = ltwperf_mdi_arrays_build((const int32_t*) first, (const int32_t*) count,
                                             (uint32_t) drawcount, commands, (uint32_t) drawcount);
    if(built < 0) return -1;
    if(built == 0) return 0;
    size_t bytes = sizeof(ltwperf_arrays_command_t) * (size_t) built;
    size_t offset = stream_ring_alloc(&renderer->ring, bytes);
    if(offset == STREAM_RING_FAILED) return -1;
    ensure_ring_bound(renderer);
    es3_functions.glBufferSubData(GL_DRAW_INDIRECT_BUFFER, (GLintptr) offset, (GLsizeiptr) bytes, commands);
    ltw_stats_count_ring_alloc();
    es3_functions.glMultiDrawArraysIndirectEXT(mode, (const void*) offset, built, 0);
    restore_state(renderer);
    return built;
}
