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

#define LTWPERF_BOTTLENECK_UNKNOWN 0
#define LTWPERF_BOTTLENECK_SHADER_COMPILE 1
#define LTWPERF_BOTTLENECK_MEMORY_BOUND 2
#define LTWPERF_BOTTLENECK_GPU_BOUND 3
#define LTWPERF_BOTTLENECK_CPU_BOUND 4
#define LTWPERF_BOTTLENECK_MIXED 5

#define LTWPERF_STALL_NONE 0
#define LTWPERF_STALL_GE_100MS 1
#define LTWPERF_STALL_GE_250MS 2
#define LTWPERF_STALL_GE_500MS 3
#define LTWPERF_STALL_GE_1S 4

typedef struct {
    double avg_fps;
    double fps_p1;
    double fps_p01;
    double jitter_pct;
    double spike_pct;
    double stability;
    uint32_t median_us;
    uint32_t max_us;
    uint32_t frames;
} ltwperf_frame_stats_t;

int ltwperf_frame_stats(const uint32_t* frames, uint32_t n, ltwperf_frame_stats_t* out);
int ltwperf_bottleneck(uint64_t shader_compiles, uint64_t shader_compile_us,
                       uint64_t upload_bytes, uint64_t gpu_us_total, uint64_t wall_ms);
int ltwperf_stall_bucket(uint64_t frame_us);

#ifdef __cplusplus
}
#endif

#endif //LTWPERF_H
