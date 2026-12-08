/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 */

#include "unordered_map/unordered_map.h"
#include "vgpu_shaderconv/shaderconv.h"
#include "glsl_optimizer/src/code/c_wrapper.h"
#include <GLES3/gl3.h>
#include <string.h>
#include <stdio.h>
#include <time.h>
#include <stdint.h>
#include "string_utils.h"
#include "egl.h"
#include "proc.h"
#include "stats.h"
#include "telemetry_writer.h"
#include "ltwperf.h"
#include "env.h"

#define PATCH_CACHE_SIZE 4

static bool shader_cache_disabled;

__attribute__((constructor)) static void shader_wrapper_init_env() {
    shader_cache_disabled = env_istrue("LTW_NO_SHADER_CACHE");
}

typedef struct {
    GLenum shader_type;
    const GLchar* source;
    bool source_owned;
    uint64_t patch_cache[PATCH_CACHE_SIZE];
    GLuint patch_cache_shader[PATCH_CACHE_SIZE];
    uint32_t patch_cache_next;
} shader_info_t;

typedef struct {
    GLuint frag_shader;
    GLchar* colorbindings[MAX_DRAWBUFFERS];
} program_info_t;

GLuint glCreateProgram(void) {
    if(!current_context) return 0;
    GLuint phys_program = es3_functions.glCreateProgram();
    if(phys_program == 0) return phys_program;
    program_info_t *prog_info = calloc(1, sizeof(program_info_t));
    if(prog_info == NULL) {
        printf("LTWShdrWp: failed to allocate program_info\n");
        abort();
    }
    unordered_map_put(current_context->program_map, (void*)phys_program, prog_info);
    return phys_program;
}

void glDeleteProgram(GLuint program) {
    if(!current_context) return;
    es3_functions.glDeleteProgram(program);
    program_info_t *old_programinfo = unordered_map_remove(current_context->program_map, (void*)program);
    if(old_programinfo == NULL) return;
    for(GLuint i = 0; i < MAX_DRAWBUFFERS; i++) {
        const GLchar* binding = old_programinfo->colorbindings[i];
        if(binding != NULL) free((void*)binding);
    }
    free(old_programinfo);
}

void glAttachShader( 	GLuint program,
                        GLuint shader) {
    if(!current_context) return;
    es3_functions.glAttachShader(program, shader);
    program_info_t* program_info = unordered_map_get(current_context->program_map, (void*)program);
    shader_info_t* shader_info = unordered_map_get(current_context->shader_map, (void*)shader);
    if(program_info == NULL || shader_info == NULL || shader_info->shader_type != GL_FRAGMENT_SHADER) return;
    program_info->frag_shader = shader;
}

void glBindFragDataLocation( 	GLuint program,
                                GLuint colorNumber,
                                const char * name) {
    if(!current_context) return;
    program_info_t *program_info = unordered_map_get(current_context->program_map, (void*)program);
    if(program_info == NULL || colorNumber >= MAX_DRAWBUFFERS) return;
    // Insert binding name at the specific index
    GLchar** pname = &program_info->colorbindings[colorNumber];
    if(asprintf(pname, "%s", name) == -1) {
        *pname = NULL;
    }
}

void glGetShaderiv(GLuint shader, GLuint pname, GLint* params) {
    if(!current_context) return;
    shader_info_t* shader_info = unordered_map_get(current_context->shader_map, (void*)shader);
    if(shader_info != NULL && shader_info->shader_type == GL_FRAGMENT_SHADER && pname == GL_COMPILE_STATUS) {
        // HACK: ignore compile results for frag shaders, as some drivers may not compile them without explicit fragouts
        // (which we add at link-time)
        *params = GL_TRUE;
        return;
    }
    es3_functions.glGetShaderiv(shader, pname, params);
}

static void insert_fragout_pos(char* source, int* size, const char* name, GLuint pos) {
    char src_string[256] = { 0 };
    char dst_string[256] = { 0 };
    snprintf(src_string, sizeof(src_string), "/* LTW INSERT LOCATION %s LTW */", name);
    snprintf(dst_string, sizeof(dst_string), "layout(location = %u) ", pos);
    gl4es_inplace_replace_simple(source, size, src_string, dst_string);
}

static uint64_t colorbindings_hash(program_info_t* program_info) {
    uint64_t hash = LTWPERF_FNV_SEED;
    for(GLuint i = 0; i < MAX_DRAWBUFFERS; i++) {
        const char* colorbind = program_info->colorbindings[i];
        hash = ltwperf_fnv1a(&i, sizeof(i), hash);
        if(colorbind != NULL) {
            hash = ltwperf_fnv1a(colorbind, strlen(colorbind) + 1, hash);
        }
    }
    return hash;
}

static GLuint shader_patch_cache_get(shader_info_t* shader, uint64_t hash) {
    for(uint32_t i = 0; i < PATCH_CACHE_SIZE; i++) {
        if(shader->patch_cache_shader[i] != 0 && shader->patch_cache[i] == hash) {
            return shader->patch_cache_shader[i];
        }
    }
    return 0;
}

static void shader_patch_cache_put(shader_info_t* shader, uint64_t hash, GLuint patched_shader) {
    for(uint32_t i = 0; i < PATCH_CACHE_SIZE; i++) {
        if(shader->patch_cache[i] == hash) {
            shader->patch_cache_shader[i] = patched_shader;
            return;
        }
    }
    uint32_t slot = shader->patch_cache_next % PATCH_CACHE_SIZE;
    shader->patch_cache_next++;
    shader->patch_cache[slot] = hash;
    shader->patch_cache_shader[slot] = patched_shader;
}

void glLinkProgram(GLuint program) {
    if(!current_context) return;
    program_info_t* program_info = unordered_map_get(current_context->program_map, (void*)program);
    if(program_info == NULL || program_info->frag_shader == 0) {
        // Don't have any fragment shader to patch the locations in, fall through.
        goto fallthrough;
    }
    shader_info_t *shader = unordered_map_get(current_context->shader_map, (void*)program_info->frag_shader);
    if(shader == NULL) {
        printf("LTWShdrWp: failed to patch frag data location due to missing shader info\n");
        goto fallthrough;
    }
    uint64_t bindings_hash = colorbindings_hash(program_info);
    if(!shader_cache_disabled) {
        GLuint cached_shader = shader_patch_cache_get(shader, bindings_hash);
        if(cached_shader != 0) {
            es3_functions.glDetachShader(program, program_info->frag_shader);
            es3_functions.glAttachShader(program, cached_shader);
            es3_functions.glLinkProgram(program);
            return;
        }
    }
    int nsrc_size = (int)(strlen(shader->source) + 1);
    char* new_source = malloc(nsrc_size);
    memcpy(new_source, shader->source, nsrc_size);
    bool changesMade = false;
    for(GLuint i = 0; i < MAX_DRAWBUFFERS; i++) {
        const char* colorbind = program_info->colorbindings[i];
        if(colorbind == NULL) continue;
        insert_fragout_pos(new_source, &nsrc_size, colorbind, i);
        changesMade = true;
    }
    if(!changesMade) {
        free(new_source);
        goto fallthrough;
    }else {
        //printf("\n\n\nShader Result POST PATCH\n%s\n\n\n", new_source);
    }
    const GLchar* const_source = (const GLchar*)new_source;
    GLuint patched_shader = es3_functions.glCreateShader(GL_FRAGMENT_SHADER);
    if(patched_shader == 0) {
        free(new_source);
        printf("LTWShdrWp: failed to initialize patched shader\n");
        goto fallthrough;
    }
    es3_functions.glShaderSource(patched_shader, 1, &const_source, NULL);
    struct timespec compile_start, compile_end;
    clock_gettime(CLOCK_MONOTONIC, &compile_start);
    es3_functions.glCompileShader(patched_shader);
    clock_gettime(CLOCK_MONOTONIC, &compile_end);
    int64_t compile_ns = (int64_t)(compile_end.tv_sec - compile_start.tv_sec) * 1000000000LL +
                         (int64_t)(compile_end.tv_nsec - compile_start.tv_nsec);
    ltw_stats_count_shader_compile(compile_ns);
    if(ltw_telemetry_active() && compile_ns > 50000000LL) {
        ltw_telemetry_add_event(LTW_EVENT_SHADER_COMPILE_SLOW, (uint32_t)(compile_ns / 1000000LL));
    }
    free(new_source);
    GLint compileStatus;
    es3_functions.glGetShaderiv(patched_shader, GL_COMPILE_STATUS, &compileStatus);
    if(compileStatus != GL_TRUE) {
        GLint logSize;
        es3_functions.glGetShaderiv(patched_shader, GL_INFO_LOG_LENGTH, &logSize);
        GLchar log[logSize];
        es3_functions.glGetShaderInfoLog(patched_shader, logSize, NULL, log);
        printf("LTWShdrWp: failed to compile patched fragment shader, using default. Log:\n\n%s\n\nShader content:\n\n%s\n\n", log, const_source);
        goto fallthrough;
    }
    if(!shader_cache_disabled) {
        shader_patch_cache_put(shader, bindings_hash, patched_shader);
        es3_functions.glDetachShader(program, program_info->frag_shader);
        es3_functions.glAttachShader(program, patched_shader);
        es3_functions.glLinkProgram(program);
        return;
    }
    es3_functions.glDetachShader(program, program_info->frag_shader);
    es3_functions.glAttachShader(program, patched_shader);
    es3_functions.glLinkProgram(program);
    es3_functions.glDeleteShader(patched_shader);
    return;
    fallthrough:
    es3_functions.glLinkProgram(program);
}

GLuint glCreateShader(GLenum shaderType) {
    if(!current_context) return 0;
    GLuint phys_shader = es3_functions.glCreateShader(shaderType);
    if(phys_shader == 0) return 0;
    shader_info_t* info_struct = calloc(1, sizeof(shader_info_t));
    if(info_struct == NULL) {
        printf("LTWShdrWp: failed to allocate shader_info\n");
        abort();
    }
    info_struct->shader_type = shaderType;
    unordered_map_put(current_context->shader_map, (void*)phys_shader, info_struct);
    return phys_shader;
}

void glDeleteShader(GLuint shader) {
    if(!current_context) return;
    es3_functions.glDeleteShader(shader);
    shader_info_t * old_shaderinfo = unordered_map_remove(current_context->shader_map, (void*)shader);
    if(old_shaderinfo == NULL) return;
    for(uint32_t i = 0; i < PATCH_CACHE_SIZE; i++) {
        if(old_shaderinfo->patch_cache_shader[i] != 0) {
            es3_functions.glDeleteShader(old_shaderinfo->patch_cache_shader[i]);
        }
    }
    if(old_shaderinfo->source != NULL && old_shaderinfo->source_owned) free((void*)old_shaderinfo->source);
    free(old_shaderinfo);
}

void glShaderSource(GLuint shader, GLsizei count, const GLchar *const*string, const GLint *length) {
    if(!current_context) return;
    shader_info_t* shader_info = unordered_map_get(current_context->shader_map, (void*)shader);
    if(shader_info == NULL) {
        printf("LTWShdrWp: shader_info missing for shader %u\n", shader);
        es3_functions.glShaderSource(shader, count, string, length);
        return;
    }

    GLchar* target_string = concat_shader_sources(count, string, length);
    if(target_string == NULL) {
        printf("LTWShdrWp: failed to concatenate source of shader %u\n", shader);
        return;
    }
    GLchar* new_source = NULL;
    bool newly_owned = false;
    uint64_t conv_key = 0;
    const char* cached_source = NULL;
    if(!shader_cache_disabled) {
        conv_key = ltwperf_fnv1a(target_string, strlen(target_string), LTWPERF_FNV_SEED);
        conv_key = ltwperf_fnv1a(&shader_info->shader_type, sizeof(shader_info->shader_type), conv_key);
        GLint version = current_context->shader_version;
        conv_key = ltwperf_fnv1a(&version, sizeof(version), conv_key);
        cached_source = ltwperf_shader_cache_get(conv_key);
    }
    if(cached_source != NULL) {
        new_source = (GLchar*) cached_source;
        newly_owned = false;
    }else {
        new_source = optimize_shader(target_string, shader_info->shader_type, 460, current_context->shader_version);
        newly_owned = new_source != NULL;
        if(!shader_cache_disabled && new_source != NULL) {
            ltwperf_shader_cache_put(conv_key, new_source, strlen(new_source) + 1);
        }
    }
    if(shader_info->source != NULL && shader_info->source_owned) free((void*)shader_info->source);
    if(!new_source) {
        printf("LTWShdrWp: failed to convert&optimize shader %u, skipping\n", shader);
        goto end;
    } else {
       // printf("\n\n\nShader Result\n%s\n\n\n", new_source);
        shader_info->source = new_source;
        shader_info->source_owned = newly_owned;
    }
    es3_functions.glShaderSource(shader, 1, &shader_info->source, 0);
    end:
    free(target_string);
}

GLint glGetUniformLocation(GLuint program, const GLchar* name) {
    if(!current_context || !name) return -1;
    GLint location = es3_functions.glGetUniformLocation(program, name);
    if(location != -1) return location;
    // If we couldn't find a uniform we might have hit the renamed variable name. Let's check
    char new_name[512];
    snprintf(new_name, sizeof(new_name), "ltw_%s", name);
    return es3_functions.glGetUniformLocation(program, new_name);
}

GLint glGetUniformLocationARB(GLuint program, const GLchar* name) {
    return glGetUniformLocation(program, name);
}
