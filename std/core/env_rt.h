// std/core/env_rt.h
// Zero-heap .env file parser & environment variable accessors for Mulk (`allow: [fs, env]`)
#ifndef MULK_ENV_RT_H
#define MULK_ENV_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <ctype.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_ENV_UNUSED __attribute__((unused))
#else
#define MULK_ENV_UNUSED
#endif

MULK_ENV_UNUSED static inline void mulk_env_trim_span(const char** s, size_t* len) {
    while (*len > 0 && (**s == ' ' || **s == '\t' || **s == '\r' || **s == '\n')) {
        (*s)++;
        (*len)--;
    }
    while (*len > 0 && ((*s)[*len - 1] == ' ' || (*s)[*len - 1] == '\t' ||
                        (*s)[*len - 1] == '\r' || (*s)[*len - 1] == '\n')) {
        (*len)--;
    }
}

/// Loads `KEY=VALUE` entries from a `.env` file into the process environment without heap allocation.
/// Existing OS environment variables take precedence (`setenv(..., 0)`) unless `overwrite != 0`.
/// Returns number of keys parsed (>= 0), or -1 if the file could not be opened.
MULK_ENV_UNUSED static inline int64_t mulk_env_load_file_opts(const char* path, int overwrite) {
    if (!path || !*path) return -1;
    FILE* fp = fopen(path, "rb");
    if (!fp) return -1;

    char line[1024];
    int64_t loaded = 0;
    while (fgets(line, sizeof(line), fp) != NULL) {
        const char* p = line;
        size_t n = strlen(p);
        mulk_env_trim_span(&p, &n);
        if (n == 0 || p[0] == '#') continue;

        if (n > 7 && strncmp(p, "export", 6) == 0 && (p[6] == ' ' || p[6] == '\t')) {
            p += 6;
            n -= 6;
            mulk_env_trim_span(&p, &n);
        }

        const char* eq = (const char*)memchr(p, '=', n);
        if (!eq) continue;

        const char* kptr = p;
        size_t klen = (size_t)(eq - p);
        mulk_env_trim_span(&kptr, &klen);
        if (klen == 0 || klen >= 128) continue;

        const char* vptr = eq + 1;
        size_t vlen = n - (size_t)(eq - p) - 1;
        mulk_env_trim_span(&vptr, &vlen);

        // Strip matching single or double quotes cleanly
        if (vlen >= 2 && ((vptr[0] == '"' && vptr[vlen - 1] == '"') ||
                          (vptr[0] == '\'' && vptr[vlen - 1] == '\''))) {
            vptr++;
            vlen -= 2;
        } else {
            // Strip inline `# comment` when unquoted
            for (size_t i = 0; i < vlen; ++i) {
                if (vptr[i] == '#' && i > 0 && (vptr[i - 1] == ' ' || vptr[i - 1] == '\t')) {
                    vlen = i;
                    mulk_env_trim_span(&vptr, &vlen);
                    break;
                }
            }
        }
        if (vlen >= 512) vlen = 511;

        char kbuf[128];
        char vbuf[512];
        memcpy(kbuf, kptr, klen);
        kbuf[klen] = '\0';
        memcpy(vbuf, vptr, vlen);
        vbuf[vlen] = '\0';

#if defined(_WIN32)
        if (overwrite || !getenv(kbuf)) {
            _putenv_s(kbuf, vbuf);
        }
#else
        setenv(kbuf, vbuf, overwrite ? 1 : 0);
#endif
        loaded++;
    }
    fclose(fp);
    return loaded;
}

MULK_ENV_UNUSED static inline int64_t mulk_env_load_file(const char* path) {
    return mulk_env_load_file_opts(path, 0);
}

MULK_ENV_UNUSED static inline int64_t mulk_env_reload_file(const char* path) {
    return mulk_env_load_file_opts(path, 1);
}

MULK_ENV_UNUSED static inline const char* mulk_env_get(const char* key, const char* fallback) {
    if (!key || !*key) return fallback ? fallback : "";
    const char* v = getenv(key);
    return (v && *v) ? v : (fallback ? fallback : "");
}

MULK_ENV_UNUSED static inline int64_t mulk_env_get_i64(const char* key, int64_t fallback) {
    const char* v = (key && *key) ? getenv(key) : NULL;
    if (!v || !*v) return fallback;
    char* endp = NULL;
    long long parsed = strtoll(v, &endp, 10);
    return (endp != v) ? (int64_t)parsed : fallback;
}

MULK_ENV_UNUSED static inline int64_t mulk_env_set(const char* key, const char* val) {
    if (!key || !*key || !val) return -1;
#if defined(_WIN32)
    return _putenv_s(key, val) == 0 ? 1 : -1;
#else
    return setenv(key, val, 1) == 0 ? 1 : -1;
#endif
}

#endif // MULK_ENV_RT_H
