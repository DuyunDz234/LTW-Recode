/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 */

#include "telemetry.h"
#include "ltwperf.h"
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define LTW_FRAME_CLAMP_US 1000000u
#define LTW_EVENT_KEEP_US (60ULL * 1000000ULL)

static ltw_telemetry_t telemetry_instance;

ltw_telemetry_t* ltw_telemetry(void) {
    return &telemetry_instance;
}

void ltw_telemetry_reset(void) {
    memset(&telemetry_instance, 0, sizeof(telemetry_instance));
}

void ltw_telemetry_record_frame(uint32_t frame_us) {
    if(frame_us > LTW_FRAME_CLAMP_US) frame_us = LTW_FRAME_CLAMP_US;
    ltw_telemetry_t *t = &telemetry_instance;
    t->frame_us[t->head] = frame_us;
    t->head = (t->head + 1) % LTW_TELEMETRY_RING_FRAMES;
    if(t->count < LTW_TELEMETRY_RING_FRAMES) t->count++;
    t->frames_recorded++;
    if(frame_us >= 100000) {
        t->stall_100++;
        if(frame_us >= 250000) {
            t->stall_250++;
            if(frame_us >= 500000) {
                t->stall_500++;
                if(frame_us >= 1000000) t->stall_1000++;
            }
        }
    }
    if(frame_us >= 100000) {
        ltw_telemetry_add_event(LTW_EVENT_FRAME_STALL, frame_us);
    }
}

static uint64_t telemetry_now_us(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t) ts.tv_sec * 1000000ULL + (uint64_t) ts.tv_nsec / 1000ULL;
}

void ltw_telemetry_add_event(uint8_t type, uint32_t value) {
    ltw_telemetry_t *t = &telemetry_instance;
    telemetry_event_t *ev = &t->events[t->ev_head];
    ev->timestamp_us = telemetry_now_us();
    ev->type = type;
    ev->value = value;
    t->ev_head = (t->ev_head + 1) % LTW_TELEMETRY_MAX_EVENTS;
    if(t->ev_count < LTW_TELEMETRY_MAX_EVENTS) t->ev_count++;
}

void ltw_telemetry_add_self_overhead(uint32_t ns) {
    telemetry_instance.self_overhead_ns += ns;
}

void ltw_telemetry_snapshot(telemetry_summary_t *out) {
    memset(out, 0, sizeof(*out));
    ltw_telemetry_t *t = &telemetry_instance;
    uint32_t n = t->count;
    if(n == 0) return;

    uint32_t flat[LTW_TELEMETRY_RING_FRAMES];
    uint32_t tail = t->head >= n ? t->head - n : t->head + LTW_TELEMETRY_RING_FRAMES - n;
    for(uint32_t i = 0; i < n; i++) {
        flat[i] = t->frame_us[(tail + i) % LTW_TELEMETRY_RING_FRAMES];
    }

    ltwperf_frame_stats_t stats;
    if(ltwperf_frame_stats(flat, n, &stats)) {
        out->frames = stats.frames;
        out->avg_fps = stats.avg_fps;
        out->median_us = stats.median_us;
        out->max_us = stats.max_us;
        out->fps_p1 = stats.fps_p1;
        out->fps_p01 = stats.fps_p01;
        out->jitter_pct = stats.jitter_pct;
        out->spike_pct = stats.spike_pct;
        out->stability = stats.stability;
    }
    out->self_overhead_ns_per_frame =
            t->frames_recorded > 0 ? (double) t->self_overhead_ns / (double) t->frames_recorded : 0.0;
}

const char* ltw_telemetry_bottleneck(const telemetry_counters_t *delta, uint64_t wall_ms) {
    switch(ltwperf_bottleneck(delta->shader_compiles, delta->shader_compile_us,
                              delta->upload_bytes, delta->gpu_us_total, wall_ms)) {
        case LTWPERF_BOTTLENECK_SHADER_COMPILE: return "shader-compile";
        case LTWPERF_BOTTLENECK_MEMORY_BOUND: return "memory-bound";
        case LTWPERF_BOTTLENECK_GPU_BOUND: return "gpu-bound";
        case LTWPERF_BOTTLENECK_CPU_BOUND: return "cpu-bound";
        case LTWPERF_BOTTLENECK_MIXED: return "mixed";
        default: return "unknown";
    }
}

typedef struct {
    char *p;
    size_t left;
    bool truncated;
} json_writer_t;

static void json_app(json_writer_t *w, const char *fmt, ...) __attribute__((format(printf, 2, 3)));
static void json_app(json_writer_t *w, const char *fmt, ...) {
    if(w->truncated || w->left < 2) {
        w->truncated = true;
        return;
    }
    va_list ap;
    va_start(ap, fmt);
    int written = vsnprintf(w->p, w->left, fmt, ap);
    va_end(ap);
    if(written < 0 || (size_t) written >= w->left) {
        w->truncated = true;
        return;
    }
    w->p += written;
    w->left -= (size_t) written;
}

size_t ltw_telemetry_build_json(const ltw_telemetry_t *t, const telemetry_counters_t *counters,
                                const telemetry_summary_t *summary, uint64_t wall_ms,
                                const char *bottleneck, uint64_t now_us,
                                char *buf, size_t size) {
    if(size == 0) return 0;
    json_writer_t w = { buf, size, false };
    json_app(&w, "{\"version\":1,\"timestamp_us\":%llu,\"interval_ms\":%llu,\"frames\":%u,"
                 "\"avg_fps\":%.2f,\"fps_p1\":%.2f,\"fps_p01\":%.2f,\"jitter_pct\":%.2f,"
                 "\"spike_pct\":%.2f,\"stability\":%.1f,\"median_us\":%u,\"max_us\":%u,"
                 "\"bottleneck\":\"%s\",\"counters\":{",
             (unsigned long long) now_us, (unsigned long long) wall_ms,
             summary->frames, summary->avg_fps, summary->fps_p1, summary->fps_p01,
             summary->jitter_pct, summary->spike_pct, summary->stability,
             summary->median_us, summary->max_us, bottleneck);
    json_app(&w, "\"draw_calls\":%llu,\"shader_compiles\":%llu,\"shader_compile_us\":%llu,"
                 "\"uploads\":%llu,\"upload_bytes\":%llu,\"texcache_hits\":%llu,"
                 "\"texcache_misses\":%llu,\"drawbuffers_saved\":%llu,\"gl_errors\":%llu,"
                 "\"ring_waits\":%llu,\"ring_fallbacks\":%llu,\"gpu_us_total\":%llu}",
             (unsigned long long) counters->draw_calls,
             (unsigned long long) counters->shader_compiles,
             (unsigned long long) counters->shader_compile_us,
             (unsigned long long) counters->uploads,
             (unsigned long long) counters->upload_bytes,
             (unsigned long long) counters->texcache_hits,
             (unsigned long long) counters->texcache_misses,
             (unsigned long long) counters->drawbuffers_saved,
             (unsigned long long) counters->gl_errors,
             (unsigned long long) counters->ring_waits,
             (unsigned long long) counters->ring_fallbacks,
             (unsigned long long) counters->gpu_us_total);
    json_app(&w, ",\"stalls\":{\"ge100\":%u,\"ge250\":%u,\"ge500\":%u,\"ge1000\":%u}",
             t->stall_100, t->stall_250, t->stall_500, t->stall_1000);
    json_app(&w, ",\"self_overhead_ns_per_frame\":%.1f,\"events\":[",
             summary->self_overhead_ns_per_frame);
    uint32_t ev_total = t->ev_count;
    for(uint32_t i = 0; i < ev_total; i++) {
        uint32_t idx = (t->ev_head + LTW_TELEMETRY_MAX_EVENTS - ev_total + i) % LTW_TELEMETRY_MAX_EVENTS;
        const telemetry_event_t *ev = &t->events[idx];
        json_app(&w, "%s{\"t_us\":%llu,\"type\":%u,\"value\":%u}",
                 i > 0 ? "," : "",
                 (unsigned long long) ev->timestamp_us, ev->type, ev->value);
    }
    json_app(&w, "],\"recent_frames\":[");
    uint32_t recent = t->count < 256 ? t->count : 256;
    for(uint32_t i = 0; i < recent; i++) {
        uint32_t idx = (t->head + LTW_TELEMETRY_RING_FRAMES - recent + i) % LTW_TELEMETRY_RING_FRAMES;
        json_app(&w, "%s%u", i > 0 ? "," : "", t->frame_us[idx]);
    }
    json_app(&w, "]}");
    if(w.truncated) return 0;
    return (size_t) (w.p - buf);
}
