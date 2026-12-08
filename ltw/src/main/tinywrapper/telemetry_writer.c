/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 */

#include "telemetry_writer.h"
#include "config.h"
#include "ltwlog.h"
#include "stats.h"
#include "env.h"
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <dirent.h>
#include <stdatomic.h>
#include <sys/stat.h>
#include <sys/types.h>

#define LTW_TELEMETRY_DEFAULT_INTERVAL_MS 1000
#define LTW_TELEMETRY_MIN_INTERVAL_MS 250
#define LTW_TELEMETRY_MAX_INTERVAL_MS 5000
#define LTW_TELEMETRY_FALLBACK_PATH "/sdcard/Documents/LTW/telemetry.json"
#define LTW_TELEMETRY_KEEP_FILES 30
#define LTW_TELEMETRY_PRUNE_MAX 128

static bool telemetry_on;
static atomic_bool writer_running;
static pthread_t writer_thread;
static char telemetry_path[512];
static uint64_t interval_ms = LTW_TELEMETRY_DEFAULT_INTERVAL_MS;
static telemetry_counters_t prev_counters;
static bool prev_valid;
static bool write_warned;
static char fallback_path_buf[512];

bool ltw_telemetry_active(void) {
    return telemetry_on;
}

static void telemetry_mkdir_parents(const char *path) {
    char tmp[512];
    size_t len = strlen(path);
    if(len == 0 || len >= sizeof(tmp)) return;
    memcpy(tmp, path, len + 1);
    for(char *p = tmp + 1; *p; p++) {
        if(*p == '/') {
            *p = '\0';
            mkdir(tmp, 0755);
            *p = '/';
        }
    }
}

static uint64_t telemetry_env_interval(void) {
    const char *value = getenv("LTW_TELEMETRY_INTERVAL_MS");
    if(value == NULL || *value == 0) return LTW_TELEMETRY_DEFAULT_INTERVAL_MS;
    char *end = NULL;
    long parsed = strtol(value, &end, 10);
    if(end == value) return LTW_TELEMETRY_DEFAULT_INTERVAL_MS;
    if(parsed < LTW_TELEMETRY_MIN_INTERVAL_MS) return LTW_TELEMETRY_MIN_INTERVAL_MS;
    if(parsed > LTW_TELEMETRY_MAX_INTERVAL_MS) return LTW_TELEMETRY_MAX_INTERVAL_MS;
    return (uint64_t) parsed;
}

static uint64_t telemetry_now_us(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t) ts.tv_sec * 1000000ULL + (uint64_t) ts.tv_nsec / 1000ULL;
}

static const char* telemetry_fallback_path(void) {
    const char *dir = getenv("LTW_TELEMETRY_FALLBACK_DIR");
    if(dir == NULL || *dir == 0) dir = getenv("LTW_DOCS_DIR");
    if(dir == NULL || *dir == 0) dir = "/sdcard/Documents/LTW";
    if(dir == NULL || *dir == 0) dir = getenv("HOME");
    if(dir == NULL || *dir == 0) dir = ".";
    snprintf(fallback_path_buf, sizeof(fallback_path_buf), "%s/telemetry.json", dir);
    return fallback_path_buf;
}

static void telemetry_write_file(const char *json, size_t len) {
    const char *dest = telemetry_path;
    char tmp[560];
    snprintf(tmp, sizeof(tmp), "%s.tmp", dest);
    FILE *f = fopen(tmp, "w");
    if(f == NULL) {
        dest = telemetry_fallback_path();
        telemetry_mkdir_parents(dest);
        snprintf(tmp, sizeof(tmp), "%s.tmp", dest);
        f = fopen(tmp, "w");
        if(f == NULL) {
            if(!write_warned) {
                printf("LTW telemetry: cannot write %s nor fallback %s\n",
                       telemetry_path, tmp);
                write_warned = true;
            }
            return;
        }
        if(!write_warned) {
            printf("LTW telemetry: primary path unavailable, writing %s instead\n", dest);
            write_warned = true;
        }
    }
    size_t written = fwrite(json, 1, len, f);
    fclose(f);
    if(written != len) {
        unlink(tmp);
        return;
    }
    if(rename(tmp, dest) != 0) {
        unlink(tmp);
        if(!write_warned) {
            printf("LTW telemetry: cannot rename %s to %s\n", tmp, dest);
            write_warned = true;
        }
    }
}

static void telemetry_ensure_dirs(const char *base) {
    char dir[512];
    snprintf(dir, sizeof(dir), "%s", base);
    mkdir(dir, 0755);
    snprintf(dir, sizeof(dir), "%s/telemetry", base);
    mkdir(dir, 0755);
    snprintf(dir, sizeof(dir), "%s/logs", base);
    mkdir(dir, 0755);
}

static char session_stamp[32];
static bool session_stamp_valid;

static void telemetry_session_stamp(char *buf, size_t size) {
    if(session_stamp_valid) {
        snprintf(buf, size, "%s", session_stamp);
        return;
    }
    time_t now = time(NULL);
    struct tm tm_now;
    localtime_r(&now, &tm_now);
    strftime(buf, size, "%Y%m%d-%H%M%S", &tm_now);
    snprintf(session_stamp, sizeof(session_stamp), "%s", buf);
    session_stamp_valid = true;
}

static void telemetry_resolve_path(void) {
    const char *path = getenv("LTW_TELEMETRY_FILE");
    if(path != NULL && *path != 0) {
        snprintf(telemetry_path, sizeof(telemetry_path), "%s", path);
        telemetry_mkdir_parents(telemetry_path);
        return;
    }
    const char *base = ltw_base_dir();
    telemetry_ensure_dirs(base);
    char stamp[32];
    telemetry_session_stamp(stamp, sizeof(stamp));
    snprintf(telemetry_path, sizeof(telemetry_path), "%s/telemetry/telemetry-%s.json",
             base, stamp);
}

static int telemetry_name_cmp(const void *a, const void *b) {
    return strcmp((const char*) a, (const char*) b);
}

static void telemetry_prune_old_files(void) {
    char dir[512];
    snprintf(dir, sizeof(dir), "%s/telemetry", ltw_base_dir());
    DIR *d = opendir(dir);
    if(d == NULL) return;
    static char names[LTW_TELEMETRY_PRUNE_MAX][64];
    size_t count = 0;
    struct dirent *entry;
    while((entry = readdir(d)) != NULL) {
        size_t len = strlen(entry->d_name);
        if(len >= 10 && len < sizeof(names[count]) && strncmp(entry->d_name, "telemetry-", 10) == 0
                && strcmp(entry->d_name + len - 5, ".json") == 0) {
            snprintf(names[count], sizeof(names[count]), "%s", entry->d_name);
            count++;
        }
    }
    closedir(d);
    if(count <= LTW_TELEMETRY_KEEP_FILES) return;
    qsort(names, count, sizeof(names[0]), telemetry_name_cmp);
    size_t remove_count = count - LTW_TELEMETRY_KEEP_FILES;
    for(size_t i = 0; i < remove_count; i++) {
        char path[576];
        snprintf(path, sizeof(path), "%s/%s", dir, names[i]);
        unlink(path);
    }
    printf("LTW telemetry: pruned %zu old session files\n", remove_count);
}

void ltw_telemetry_writer_tick(const telemetry_counters_t *current, uint64_t tick_ms) {
    telemetry_resolve_path();
    if(telemetry_path[0] == '\0') return;
    telemetry_counters_t delta;
    if(prev_valid && tick_ms > 0) {
        uint64_t *d = (uint64_t*) &delta;
        const uint64_t *cur = (const uint64_t*) current;
        const uint64_t *prv = (const uint64_t*) &prev_counters;
        for(size_t i = 0; i < sizeof(delta) / sizeof(uint64_t); i++) {
            d[i] = cur[i] > prv[i] ? cur[i] - prv[i] : 0;
        }
    } else {
        memset(&delta, 0, sizeof(delta));
    }
    prev_counters = *current;
    prev_valid = true;

    telemetry_summary_t summary;
    ltw_telemetry_snapshot(&summary);
    const char *bottleneck = ltw_telemetry_bottleneck(&delta, tick_ms);
    char json[LTW_TELEMETRY_JSON_SIZE];
    size_t len = ltw_telemetry_build_json(ltw_telemetry(), current, &summary,
                                          tick_ms, bottleneck, telemetry_now_us(),
                                          json, sizeof(json));
    if(len > 0) telemetry_write_file(json, len);
}

static void *telemetry_writer_loop(void *arg) {
    (void) arg;
    telemetry_counters_t counters;
    while(atomic_load(&writer_running)) {
        struct timespec ts;
        ts.tv_sec = (time_t) (interval_ms / 1000);
        ts.tv_nsec = (long) ((interval_ms % 1000) * 1000000L);
        nanosleep(&ts, NULL);
        if(!atomic_load(&writer_running)) break;
        ltw_stats_fill_counters(&counters);
        ltw_telemetry_writer_tick(&counters, interval_ms);
    }
    return NULL;
}

bool ltw_telemetry_writer_start(void) {
    ltw_conf_load();
    telemetry_on = ltw_conf_telemetry();
    const char *base = ltw_base_dir();
    ltw_log_printf("LTW startup: base dir %s, config source: %s, telemetry: %s\n",
                   base, ltw_conf_source(), telemetry_on ? "ON" : "OFF");
    if(!telemetry_on) return false;
    char tdir[512];
    snprintf(tdir, sizeof(tdir), "%s/telemetry", base);
    char probe_err[256];
    if(ltw_probe_writable(tdir, probe_err, sizeof(probe_err))) {
        ltw_log_printf("LTW telemetry: target dir %s writable\n", tdir);
    } else {
        ltw_log_printf("LTW telemetry: target dir %s NOT writable: %s\n",
                       tdir, probe_err);
    }
    telemetry_prune_old_files();
    telemetry_resolve_path();
    interval_ms = telemetry_env_interval();
    telemetry_mkdir_parents(telemetry_path);
    atomic_store(&writer_running, true);
    if(pthread_create(&writer_thread, NULL, telemetry_writer_loop, NULL) != 0) {
        printf("LTW telemetry: failed to start writer thread\n");
        atomic_store(&writer_running, false);
        telemetry_on = false;
        return false;
    }
    printf("LTW telemetry: enabled, writing %s every %llu ms\n",
           telemetry_path, (unsigned long long) interval_ms);
    return true;
}

void ltw_telemetry_writer_stop(void) {
    if(!telemetry_on) return;
    atomic_store(&writer_running, false);
    pthread_join(writer_thread, NULL);
    telemetry_on = false;
}

#ifdef __ANDROID__
__attribute__((constructor)) static void telemetry_writer_autostart(void) {
    ltw_telemetry_writer_start();
}
#endif
