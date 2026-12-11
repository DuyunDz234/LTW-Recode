#include <stdio.h>
#include <string.h>
#include <stdint.h>
#include <math.h>

#include "ltwperf.h"

static int failures = 0;

#define CHECK(cond, msg)                                                       \
    do {                                                                       \
        if(!(cond)) {                                                          \
            printf("FAIL: %s (line %d)\n", msg, __LINE__);                     \
            failures++;                                                       \
        }                                                                      \
    } while(0)

static void test_fnv1a_vectors(void) {
    CHECK(ltwperf_fnv1a("", 0, LTWPERF_FNV_SEED) == 0xcbf29ce484222325ULL,
          "ltwperf: fnv1a empty basis");
    CHECK(ltwperf_fnv1a("a", 1, LTWPERF_FNV_SEED) == 0xaf63dc4c8601ec8cULL,
          "ltwperf: fnv1a single byte");
    CHECK(ltwperf_fnv1a("foobar", 6, LTWPERF_FNV_SEED) == 0x85944171f73967e8ULL,
          "ltwperf: fnv1a known vector");
}

static void test_shader_cache(void) {
    uint64_t key = 0x123456789abcdef0ULL;
    const char* value = "void main() {}";
    ltwperf_shader_cache_put(key, value, strlen(value));
    const char* got = ltwperf_shader_cache_get(key);
    CHECK(got != NULL, "ltwperf: shader cache hit");
    if(got) {
        CHECK(strcmp(got, value) == 0, "ltwperf: shader cache content");
        CHECK(got[strlen(value)] == '\0', "ltwperf: shader cache NUL terminated");
    }
    CHECK(ltwperf_shader_cache_get(0xdeadbeefdeadbeefULL) == NULL, "ltwperf: cache miss is NULL");
    ltwperf_shader_cache_put(key, "other", 5);
    got = ltwperf_shader_cache_get(key);
    CHECK(got && strcmp(got, value) == 0, "ltwperf: duplicate put keeps first value");
}

static void test_convert_identity(void) {
    const uint8_t swizzle[4] = {0, 1, 2, 3};
    const uint8_t input[8] = {10, 20, 30, 40, 50, 60, 70, 80};
    uint8_t output[8] = {0};
    int rc = ltwperf_convert_ubyte(input, 2, 1, 2, output, swizzle, 4, 4);
    CHECK(rc == 1, "ltwperf: convert rgba identity handled");
    CHECK(memcmp(output, input, 8) == 0, "ltwperf: convert rgba identity is a copy");
}

static void test_convert_swizzle(void) {
    const uint8_t swizzle[4] = {2, 1, 0, 3};
    const uint8_t input[4] = {1, 2, 3, 4};
    uint8_t output[4] = {0};
    int rc = ltwperf_convert_ubyte(input, 1, 1, 1, output, swizzle, 4, 4);
    CHECK(rc == 1, "ltwperf: convert bgra handled");
    CHECK(output[0] == 3 && output[1] == 2 && output[2] == 1 && output[3] == 4,
          "ltwperf: convert bgra swizzle");
}

static void test_convert_rgb(void) {
    const uint8_t swizzle[4] = {0, 1, 2, 3};
    const uint8_t input[6] = {1, 2, 3, 4, 5, 6};
    uint8_t output[8] = {9, 9, 9, 9, 9, 9, 9, 9};
    int rc = ltwperf_convert_ubyte(input, 2, 1, 2, output, swizzle, 3, 4);
    CHECK(rc == 1, "ltwperf: convert rgb handled");
    CHECK(output[0] == 1 && output[1] == 2 && output[2] == 3 && output[3] == 255 &&
          output[4] == 4 && output[5] == 5 && output[6] == 6 && output[7] == 255,
          "ltwperf: convert rgb expands opaque alpha");
}

static void test_convert_row_stride(void) {
    const uint8_t swizzle[4] = {0, 1, 2, 3};
    const uint8_t input[24] = {
        1, 2, 3, 4, 5, 6, 9, 9, 9, 9, 9, 9,
        7, 8, 9, 10, 11, 12, 9, 9, 9, 9, 9, 9,
    };
    uint8_t output[16] = {0};
    int rc = ltwperf_convert_ubyte(input, 4, 2, 2, output, swizzle, 3, 4);
    CHECK(rc == 1, "ltwperf: convert row-stride handled");
    const uint8_t expected[16] = {
        1, 2, 3, 255, 4, 5, 6, 255,
        7, 8, 9, 255, 10, 11, 12, 255,
    };
    CHECK(memcmp(output, expected, 16) == 0, "ltwperf: convert honors unpack row stride");
}

static void test_convert_unsupported(void) {
    const uint8_t swizzle[4] = {0, 1, 2, 3};
    const uint8_t input[2] = {0, 0};
    uint8_t output[8] = {0};
    int rc = ltwperf_convert_ubyte(input, 1, 1, 1, output, swizzle, 2, 4);
    CHECK(rc == 0, "ltwperf: two-channel input rejected");
    rc = ltwperf_convert_ubyte(NULL, 1, 1, 1, output, swizzle, 4, 4);
    CHECK(rc == 0, "ltwperf: null input rejected");
}

static void test_frame_stats(void) {
    ltwperf_frame_stats_t stats;
    uint32_t uniform[64];
    for(int i = 0; i < 64; i++) uniform[i] = 16667;
    CHECK(ltwperf_frame_stats(uniform, 64, &stats) == 1, "ltwperf: frame stats computed");
    CHECK(stats.frames == 64, "ltwperf: frame count echoed");
    CHECK(stats.median_us == 16667, "ltwperf: median of uniform input");
    CHECK(stats.max_us == 16667, "ltwperf: max of uniform input");
    CHECK(stats.jitter_pct == 0.0, "ltwperf: uniform input has no jitter");
    CHECK(stats.stability == 100.0, "ltwperf: uniform input fully stable");
    CHECK(fabs(stats.avg_fps - 1000000.0 / 16667.0) < 1e-9, "ltwperf: avg_fps formula");

    uint32_t spiky[2000];
    for(int i = 0; i < 1997; i++) spiky[i] = 16667;
    spiky[1997] = 50000;
    spiky[1998] = 100000;
    spiky[1999] = 200000;
    CHECK(ltwperf_frame_stats(spiky, 2000, &stats) == 1, "ltwperf: spiky stats computed");
    CHECK(stats.max_us == 200000, "ltwperf: spiky max captured");
    CHECK(fabs(stats.spike_pct - 0.15) < 1e-9, "ltwperf: spike percentage");
    CHECK(fabs(stats.fps_p01 - 20.0) < 1e-9, "ltwperf: 0.1% low from p999 index");
    CHECK(stats.fps_p01 < stats.fps_p1, "ltwperf: 0.1% low below 1% low");

    CHECK(ltwperf_frame_stats(NULL, 10, &stats) == 0, "ltwperf: null frames rejected");
    CHECK(ltwperf_frame_stats(uniform, 0, &stats) == 0, "ltwperf: zero count rejected");
    CHECK(ltwperf_frame_stats(uniform, 10, NULL) == 0, "ltwperf: null out rejected");
}

static void test_bottleneck(void) {
    CHECK(ltwperf_bottleneck(2, 19999, 0, 0, 0) == LTWPERF_BOTTLENECK_UNKNOWN,
          "ltwperf: sub-threshold shader time unknown");
    CHECK(ltwperf_bottleneck(2, 20000, 0, 0, 0) == LTWPERF_BOTTLENECK_SHADER_COMPILE,
          "ltwperf: shader-compile threshold");
    CHECK(ltwperf_bottleneck(0, 0, 8000000, 0, 0) == LTWPERF_BOTTLENECK_MEMORY_BOUND,
          "ltwperf: 8MB upload memory-bound");
    CHECK(ltwperf_bottleneck(0, 0, 7999999, 0, 0) == LTWPERF_BOTTLENECK_UNKNOWN,
          "ltwperf: sub-threshold upload unknown");
    CHECK(ltwperf_bottleneck(0, 0, 0, 800000, 1000) == LTWPERF_BOTTLENECK_GPU_BOUND,
          "ltwperf: 80% gpu time gpu-bound");
    CHECK(ltwperf_bottleneck(0, 0, 0, 300000, 1000) == LTWPERF_BOTTLENECK_CPU_BOUND,
          "ltwperf: 30% gpu time cpu-bound");
    CHECK(ltwperf_bottleneck(0, 0, 0, 500000, 1000) == LTWPERF_BOTTLENECK_MIXED,
          "ltwperf: 50% gpu time mixed");
    CHECK(ltwperf_bottleneck(0, 0, 0, 0, 0) == LTWPERF_BOTTLENECK_UNKNOWN,
          "ltwperf: no data unknown");
}

static void test_mdi_arrays_build(void) {
    const int32_t first[5] = {0, 6, 12, 18, 24};
    const int32_t count[5] = {4, 6, 0, 8, 2};
    ltwperf_arrays_command_t commands[5];
    memset(commands, 0xAA, sizeof(commands));
    int32_t built = ltwperf_mdi_arrays_build(first, count, 5, commands, 5);
    CHECK(built == 4, "ltwperf: mdi arrays skips zero-count draws");
    if(built == 4) {
        CHECK(commands[0].first == 0 && commands[0].count == 4, "ltwperf: mdi arrays first command");
        CHECK(commands[1].first == 6 && commands[1].count == 6, "ltwperf: mdi arrays second command");
        CHECK(commands[2].first == 18 && commands[2].count == 8, "ltwperf: mdi arrays third command");
        CHECK(commands[3].first == 24 && commands[3].count == 2, "ltwperf: mdi arrays fourth command");
        for(int i = 0; i < 4; i++) {
            CHECK(commands[i].instanceCount == 1, "ltwperf: mdi arrays instanceCount is 1");
            CHECK(commands[i].reservedMustBeZero == 0, "ltwperf: mdi arrays reserved word is 0");
        }
    }
    CHECK(ltwperf_mdi_arrays_build(first, count, 0, commands, 5) == 0, "ltwperf: mdi arrays empty batch");
    const int32_t zeros[2] = {0, 0};
    CHECK(ltwperf_mdi_arrays_build(zeros, zeros, 2, commands, 2) == 0, "ltwperf: mdi arrays all-zero counts");
    CHECK(ltwperf_mdi_arrays_build(NULL, NULL, 2, commands, 2) == -1, "ltwperf: mdi arrays null input falls back");
    const int32_t negative[2] = {0, -1};
    const int32_t ones[2] = {1, 1};
    CHECK(ltwperf_mdi_arrays_build(negative, ones, 2, commands, 2) == -1, "ltwperf: mdi arrays negative first falls back");
    CHECK(ltwperf_mdi_arrays_build(ones, ones, 2, commands, 1) == -1, "ltwperf: mdi arrays small capacity falls back");
}

int main(void) {
    test_fnv1a_vectors();
    test_shader_cache();
    test_frame_stats();
    test_bottleneck();
    test_mdi_arrays_build();
    test_convert_identity();
    test_convert_swizzle();
    test_convert_rgb();
    test_convert_row_stride();
    test_convert_unsupported();
    if(failures) {
        printf("%d ltwperf test(s) failed\n", failures);
        return 1;
    }
    printf("all ltwperf tests passed\n");
    return 0;
}
