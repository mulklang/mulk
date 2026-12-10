// std/net/otel_rt.h
// Vendor-Neutral OpenTelemetry OTLP/HTTP JSON Trace & Metric Exporter
#ifndef MULK_OTEL_RT_H
#define MULK_OTEL_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include "std/net/http_client_rt.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_OTEL_UNUSED __attribute__((unused))
#else
#define MULK_OTEL_UNUSED
#endif

#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#endif

/* Wall-clock time in nanoseconds since the Unix epoch. MinGW's msvcrt runtime has no
   timespec_get/TIME_UTC, so Windows reads the system FILETIME (100 ns ticks since 1601). */
static inline uint64_t mulk_otel_unix_nanos(void) {
#if defined(_WIN32)
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    uint64_t ticks = ((uint64_t)ft.dwHighDateTime << 32) | (uint64_t)ft.dwLowDateTime;
    const uint64_t epoch_delta = 116444736000000000ULL; /* 1601-01-01 to 1970-01-01 in 100 ns ticks */
    return ticks > epoch_delta ? (ticks - epoch_delta) * 100ULL : 0ULL;
#else
    struct timespec ts;
    (void)timespec_get(&ts, TIME_UTC);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
#endif
}

static inline void mulk_otel_json_escape(const char* src, char* dst, size_t cap) {
    size_t w = 0u;
    if (!src) src = "";
    for (size_t i = 0u; src[i] && w + 3u < cap; ++i) {
        unsigned char c = (unsigned char)src[i];
        if (c == '"' || c == '\\') { dst[w++] = '\\'; dst[w++] = (char)c; }
        else if (c == '\n') { dst[w++] = '\\'; dst[w++] = 'n'; }
        else if (c == '\r') { dst[w++] = '\\'; dst[w++] = 'r'; }
        else if (c == '\t') { dst[w++] = '\\'; dst[w++] = 't'; }
        else if (c >= 0x20u) { dst[w++] = (char)c; }
    }
    dst[w] = '\0';
}

static inline int64_t mulk_otel_post_json(const char* base_or_empty, const char* suffix, const char* payload) {
    const char* base = (base_or_empty && base_or_empty[0])
        ? base_or_empty
        : getenv("OTEL_EXPORTER_OTLP_ENDPOINT");
    if (!base || !base[0]) return 0;
    char url[1024], resp[1024];
    size_t blen = strlen(base);
    if (blen > 0u && base[blen - 1u] == '/') {
        snprintf(url, sizeof(url), "%s%s", base, suffix + 1);
    } else {
        snprintf(url, sizeof(url), "%s%s", base, suffix);
    }
    int status = 0;
    if (mulk_http_request("POST", url, "Content-Type: application/json\r\n",
            payload, strlen(payload), 2500, &status, resp, sizeof(resp)) != 0) {
        return -1;
    }
    return (status >= 200 && status < 300) ? 1 : -1;
}

MULK_OTEL_UNUSED static inline int64_t mulk_otel_export_span(
    const char* endpoint, const char* service, const char* span_name,
    const char* trace_id, int64_t duration_ns, int64_t rt_overruns
) {
    char esvc[128], esp[256], tid[64], payload[2048];
    mulk_otel_json_escape(service && service[0] ? service : "mulk-service", esvc, sizeof(esvc));
    mulk_otel_json_escape(span_name && span_name[0] ? span_name : "task.exec", esp, sizeof(esp));
    mulk_otel_json_escape(trace_id && trace_id[0] ? trace_id : "00000000000000000000000000000001", tid, sizeof(tid));
    uint64_t end_ns = mulk_otel_unix_nanos();
    uint64_t start_ns = (duration_ns > 0 && end_ns > (uint64_t)duration_ns) ? (end_ns - (uint64_t)duration_ns) : end_ns;
    snprintf(payload, sizeof(payload),
        "{\"resourceSpans\":[{\"resource\":{\"attributes\":[{\"key\":\"service.name\",\"value\":{\"stringValue\":\"%s\"}}]},"
        "\"scopeSpans\":[{\"scope\":{\"name\":\"mulk.otel\",\"version\":\"0.4.0\"},"
        "\"spans\":[{\"traceId\":\"%s\",\"spanId\":\"0000000000000001\",\"name\":\"%s\","
        "\"kind\":1,\"startTimeUnixNano\":\"%llu\",\"endTimeUnixNano\":\"%llu\","
        "\"attributes\":[{\"key\":\"mulk.rt_overruns\",\"value\":{\"intValue\":\"%lld\"}}],"
        "\"status\":{\"code\":1}}]}]}]}",
        esvc, tid, esp, (unsigned long long)start_ns, (unsigned long long)end_ns, (long long)rt_overruns);
    return mulk_otel_post_json(endpoint, "/v1/traces", payload);
}

MULK_OTEL_UNUSED static inline int64_t mulk_otel_export_metrics(
    const char* endpoint, const char* service,
    int64_t rt_overruns, int64_t p99_us, int64_t db_pool_active
) {
    char esvc[128], payload[2048];
    mulk_otel_json_escape(service && service[0] ? service : "mulk-service", esvc, sizeof(esvc));
    uint64_t now_ns = mulk_otel_unix_nanos();
    snprintf(payload, sizeof(payload),
        "{\"resourceMetrics\":[{\"resource\":{\"attributes\":[{\"key\":\"service.name\",\"value\":{\"stringValue\":\"%s\"}}]},"
        "\"scopeMetrics\":[{\"scope\":{\"name\":\"mulk.otel\"},\"metrics\":["
        "{\"name\":\"mulk.rt.overruns\",\"sum\":{\"dataPoints\":[{\"timeUnixNano\":\"%llu\",\"asInt\":\"%lld\"}],\"isMonotonic\":true,\"aggregationTemporality\":2}},"
        "{\"name\":\"mulk.http.p99_us\",\"gauge\":{\"dataPoints\":[{\"timeUnixNano\":\"%llu\",\"asInt\":\"%lld\"}]}},"
        "{\"name\":\"mulk.db.pool.active\",\"gauge\":{\"dataPoints\":[{\"timeUnixNano\":\"%llu\",\"asInt\":\"%lld\"}]}}"
        "]}]}]}",
        esvc, (unsigned long long)now_ns, (long long)rt_overruns,
        (unsigned long long)now_ns, (long long)p99_us,
        (unsigned long long)now_ns, (long long)db_pool_active);
    return mulk_otel_post_json(endpoint, "/v1/metrics", payload);
}

#endif
