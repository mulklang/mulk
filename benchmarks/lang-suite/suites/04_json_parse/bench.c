#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <ctype.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

static const char* skip_ws(const char* p) {
    while (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n') p++;
    return p;
}

static const char* skip_str(const char* p) {
    if (*p != '"') return NULL;
    p++;
    while (*p) {
        if (*p == '\\') { p++; if (!*p) return NULL; p++; }
        else if (*p == '"') return p + 1;
        else p++;
    }
    return NULL;
}

static const char* skip_val(const char* p) {
    p = skip_ws(p);
    if (*p == '"') return skip_str(p);
    if (*p == '{') {
        p = skip_ws(p + 1);
        if (*p == '}') return p + 1;
        while (*p) {
            p = skip_ws(p);
            if (!(p = skip_str(p))) return NULL;
            p = skip_ws(p);
            if (*p != ':') return NULL;
            if (!(p = skip_val(p + 1))) return NULL;
            p = skip_ws(p);
            if (*p == ',') { p++; continue; }
            if (*p == '}') return p + 1;
            return NULL;
        }
        return NULL;
    }
    if (*p == '[') {
        p = skip_ws(p + 1);
        if (*p == ']') return p + 1;
        while (*p) {
            if (!(p = skip_val(p))) return NULL;
            p = skip_ws(p);
            if (*p == ',') { p++; continue; }
            if (*p == ']') return p + 1;
            return NULL;
        }
        return NULL;
    }
    if (strncmp(p, "true", 4) == 0) return p + 4;
    if (strncmp(p, "false", 5) == 0) return p + 5;
    if (strncmp(p, "null", 4) == 0) return p + 4;
    if (*p == '-' || isdigit((unsigned char)*p)) {
        if (*p == '-') p++;
        while (isdigit((unsigned char)*p)) p++;
        if (*p == '.') { p++; while (isdigit((unsigned char)*p)) p++; }
        if (*p == 'e' || *p == 'E') { p++; if (*p == '+' || *p == '-') p++; while (isdigit((unsigned char)*p)) p++; }
        return p;
    }
    return NULL;
}

static int parse_payload(const char* s, int64_t* uid, char* role, size_t rcap, int64_t* active, int64_t* retries) {
    const char* p = skip_ws(s);
    if (*p != '{') return 0;
    p = skip_ws(p + 1);
    while (*p && *p != '}') {
        const char* ks = p + 1;
        const char* ke = skip_str(p);
        if (!ke) return 0;
        size_t kl = (size_t)(ke - 1 - ks);
        p = skip_ws(ke);
        if (*p != ':') return 0;
        p = skip_ws(p + 1);
        if (kl == 4 && memcmp(ks, "user", 4) == 0 && *p == '{') {
            p = skip_ws(p + 1);
            while (*p && *p != '}') {
                const char* sk = p + 1; const char* ske = skip_str(p);
                size_t skl = (size_t)(ske - 1 - sk);
                p = skip_ws(ske); p = skip_ws(p + 1);
                if (skl == 2 && memcmp(sk, "id", 2) == 0) {
                    char* ep; *uid = strtoll(p, &ep, 10); p = ep;
                } else if (skl == 4 && memcmp(sk, "role", 4) == 0 && *p == '"') {
                    const char* ve = skip_str(p);
                    size_t vl = (size_t)(ve - 1 - (p + 1));
                    if (vl >= rcap) vl = rcap - 1;
                    memcpy(role, p + 1, vl); role[vl] = '\0';
                    p = ve;
                } else if (skl == 6 && memcmp(sk, "active", 6) == 0) {
                    *active = (strncmp(p, "true", 4) == 0) ? 1 : 0;
                    p = skip_val(p);
                } else {
                    p = skip_val(p);
                }
                p = skip_ws(p);
                if (*p == ',') p = skip_ws(p + 1);
            }
            if (*p == '}') p++;
        } else if (kl == 4 && memcmp(ks, "meta", 4) == 0 && *p == '{') {
            p = skip_ws(p + 1);
            while (*p && *p != '}') {
                const char* sk = p + 1; const char* ske = skip_str(p);
                size_t skl = (size_t)(ske - 1 - sk);
                p = skip_ws(ske); p = skip_ws(p + 1);
                if (skl == 7 && memcmp(sk, "retries", 7) == 0) {
                    char* ep; *retries = strtoll(p, &ep, 10); p = ep;
                } else {
                    p = skip_val(p);
                }
                p = skip_ws(p);
                if (*p == ',') p = skip_ws(p + 1);
            }
            if (*p == '}') p++;
        } else {
            p = skip_val(p);
        }
        p = skip_ws(p);
        if (*p == ',') p = skip_ws(p + 1);
    }
    return *p == '}';
}

int main(void) {
    const char* payload = "{\"user\":{\"id\":42,\"role\":\"admin\",\"active\":true,\"tier\":\"enterprise\"},\"meta\":{\"region\":\"us-east-1\",\"retries\":3},\"tags\":[\"prod\",\"mlk\"]}";
    const int64_t iters = 2500000;
    uint64_t t0 = now_ns();
    volatile int64_t acc = 0;
    for (int64_t i = 0; i < iters; ++i) {
        int64_t uid = 0, active = 0, retries = 0;
        char role[32] = {0};
        if (parse_payload(payload, &uid, role, sizeof(role), &active, &retries)) {
            acc += uid + retries + active + (int64_t)strlen(role);
        }
    }
    uint64_t dt = now_ns() - t0;
    double ops = (double)iters * 1e9 / (double)(dt ? dt : 1);
    printf("BENCH ns=%llu val=%.1f unit=ops/s sum=%lld\n", (unsigned long long)dt, ops, (long long)acc);
    return 0;
}
