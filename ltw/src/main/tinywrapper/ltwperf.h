/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 *
 * C ABI of the ltwperf kernels. Two implementations exist and are selected at
 * build time: rust/ltwperf (Rust, preferred) and ltwperf_fallback.c (C).
 */

#ifndef LTWPERF_H
#define LTWPERF_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#define LTWPERF_FNV_SEED 0xcbf29ce484222325ULL

uint64_t ltwperf_fnv1a(const void* data, size_t len, uint64_t seed);

const char* ltwperf_shader_cache_get(uint64_t key);
void ltwperf_shader_cache_put(uint64_t key, const char* value, size_t len);

int ltwperf_convert_ubyte(const uint8_t* in, uint32_t unpack_row_length, uint32_t height,
                          uint32_t width_out, uint8_t* out, const uint8_t swizzle[4],
                          uint32_t in_channels, uint32_t alignment);

#ifdef __cplusplus
}
#endif

#endif //LTWPERF_H
