/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 *
 * Fallback implementations of the ltwperf C ABI (see rust/ltwperf) for
 * toolchains without a usable Rust installation.
 */

#include "ltwperf.h"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>

#define SHADER_CACHE_MAX_ENTRIES 4096

typedef struct {
    uint64_t key;
    char* value;
} shader_cache_entry_t;

static shader_cache_entry_t shader_cache[SHADER_CACHE_MAX_ENTRIES];
static size_t shader_cache_size;
static pthread_mutex_t shader_cache_lock = PTHREAD_MUTEX_INITIALIZER;

uint64_t ltwperf_fnv1a(const void* data, size_t len, uint64_t seed) {
    if(data == NULL) return seed;
    const uint8_t* bytes = (const uint8_t*) data;
    uint64_t hash = seed;
    for(size_t i = 0; i < len; i++) {
        hash ^= bytes[i];
        hash *= 0x100000001b3ULL;
    }
    return hash;
}

const char* ltwperf_shader_cache_get(uint64_t key) {
    pthread_mutex_lock(&shader_cache_lock);
    const char* result = NULL;
    for(size_t i = 0; i < shader_cache_size; i++) {
        if(shader_cache[i].key == key) {
            result = shader_cache[i].value;
            break;
        }
    }
    pthread_mutex_unlock(&shader_cache_lock);
    return result;
}

void ltwperf_shader_cache_put(uint64_t key, const char* value, size_t len) {
    if(value == NULL || len == 0) return;
    pthread_mutex_lock(&shader_cache_lock);
    for(size_t i = 0; i < shader_cache_size; i++) {
        if(shader_cache[i].key == key) {
            pthread_mutex_unlock(&shader_cache_lock);
            return;
        }
    }
    if(shader_cache_size < SHADER_CACHE_MAX_ENTRIES) {
        char* copy = malloc(len + 1);
        if(copy != NULL) {
            memcpy(copy, value, len);
            copy[len] = '\0';
            shader_cache[shader_cache_size].key = key;
            shader_cache[shader_cache_size].value = copy;
            shader_cache_size++;
        }
    }
    pthread_mutex_unlock(&shader_cache_lock);
}

static uint32_t row_stride_ubyte(uint32_t unpack_row_length, uint32_t in_channels, uint32_t alignment) {
    uint32_t raw = unpack_row_length * in_channels;
    if(alignment <= 1) return raw;
    uint32_t rem = raw % alignment;
    return rem == 0 ? raw : raw + (alignment - rem);
}

int ltwperf_convert_ubyte(const uint8_t* in, uint32_t unpack_row_length, uint32_t height,
                          uint32_t width_out, uint8_t* out, const uint8_t swizzle[4],
                          uint32_t in_channels, uint32_t alignment) {
    if(in == NULL || out == NULL || swizzle == NULL) return 0;
    if(unpack_row_length == 0 || height == 0 || width_out == 0) return 1;
    if(in_channels != 3 && in_channels != 4) return 0;
    size_t stride = row_stride_ubyte(unpack_row_length, in_channels, alignment ? alignment : 1);
    size_t out_row_bytes = (size_t) width_out * 4u;
    if(in_channels == 4 && swizzle[0] == 0 && swizzle[1] == 1 && swizzle[2] == 2 && swizzle[3] == 3) {
        for(uint32_t y = 0; y < height; y++) {
            memcpy(out + y * out_row_bytes, in + y * stride, out_row_bytes);
        }
        return 1;
    }
    for(uint32_t y = 0; y < height; y++) {
        const uint8_t* in_row = in + y * stride;
        uint8_t* out_row = out + y * out_row_bytes;
        if(in_channels == 4) {
            for(uint32_t x = 0; x < width_out; x++) {
                size_t base = (size_t) x * 4u;
                out_row[base] = in_row[base + swizzle[0]];
                out_row[base + 1] = in_row[base + swizzle[1]];
                out_row[base + 2] = in_row[base + swizzle[2]];
                out_row[base + 3] = in_row[base + swizzle[3]];
            }
        }else {
            for(uint32_t x = 0; x < width_out; x++) {
                size_t base = (size_t) x * 3u;
                size_t obase = (size_t) x * 4u;
                out_row[obase] = in_row[base + swizzle[0]];
                out_row[obase + 1] = in_row[base + swizzle[1]];
                out_row[obase + 2] = in_row[base + swizzle[2]];
                out_row[obase + 3] = 255;
            }
        }
    }
    return 1;
}
