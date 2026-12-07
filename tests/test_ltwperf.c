#include <stdio.h>
#include <string.h>
#include <stdint.h>

#include "ltwperf.h"

static int failures = 0;

#define CHECK(cond, msg)                                                       \
    do {                                                                       \
        if(!(cond)) {                                                          \
            printf("FAIL: %s (line %d)\n", msg, __LINE__);                     \
            failures++;                                                        \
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

int main(void) {
    test_fnv1a_vectors();
    test_shader_cache();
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
