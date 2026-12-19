// std/db/sqlite_driver_rt.h
// Zero-Cargo-Dependency Genuine Embedded SQLite3 Driver via POSIX dlopen("libsqlite3")
// Supports prepared statements, parameter binding, JOINs, CTEs, CHECK, FOREIGN KEYs & SAVEPOINTs
#ifndef MULK_SQLITE_DRIVER_RT_H
#define MULK_SQLITE_DRIVER_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__unix__) || defined(__APPLE__)
#include <dlfcn.h>
#include <pthread.h>
#elif defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_SQ3_UNUSED __attribute__((unused))
#else
#define MULK_SQ3_UNUSED
#endif

#define MULK_SQLITE_OK 0
#define MULK_SQLITE_ROW 100
#define MULK_SQLITE_DONE 101
#define MULK_SQLITE_OPEN_READWRITE 0x00000002
#define MULK_SQLITE_OPEN_CREATE 0x00000004
#define MULK_SQLITE_PREPARE_PERSISTENT 0x01u
#define MULK_SQLITE_STATIC ((void (*)(void*))0)
#define MULK_SQLITE_TRANSIENT ((void (*)(void*))-1)

typedef int (*mulk_sq3_open_fn)(const char*, void**, int, const char*);
typedef int (*mulk_sq3_close_fn)(void*);
typedef int (*mulk_sq3_exec_fn)(void*, const char*, void*, void*, char**);
typedef int (*mulk_sq3_prepare_fn)(void*, const char*, int, void**, const char**);
typedef int (*mulk_sq3_prepare_v3_fn)(void*, const char*, int, unsigned int, void**, const char**);
typedef int (*mulk_sq3_step_fn)(void*);
typedef int (*mulk_sq3_finalize_fn)(void*);
typedef int (*mulk_sq3_reset_fn)(void*);
typedef int (*mulk_sq3_bind_text_fn)(void*, int, const char*, int, void (*)(void*));
typedef int (*mulk_sq3_bind_i64_fn)(void*, int, int64_t);
typedef int (*mulk_sq3_bind_f64_fn)(void*, int, double);
typedef int (*mulk_sq3_bind_null_fn)(void*, int);
typedef int (*mulk_sq3_col_count_fn)(void*);
typedef int (*mulk_sq3_col_type_fn)(void*, int);
typedef const char* (*mulk_sq3_col_name_fn)(void*, int);
typedef const unsigned char* (*mulk_sq3_col_text_fn)(void*, int);
typedef int (*mulk_sq3_col_bytes_fn)(void*, int);
typedef int64_t (*mulk_sq3_col_i64_fn)(void*, int);
typedef double (*mulk_sq3_col_f64_fn)(void*, int);
typedef int (*mulk_sq3_changes_fn)(void*);
typedef void (*mulk_sq3_free_fn)(void*);
typedef const char* (*mulk_sq3_errmsg_fn)(void*);
typedef int (*mulk_sq3_clear_bindings_fn)(void*);

typedef struct {
    int loaded;
    int available;
    void* lib;
    mulk_sq3_open_fn open_v2;
    mulk_sq3_close_fn close;
    mulk_sq3_exec_fn exec;
    mulk_sq3_prepare_fn prepare_v2;
    mulk_sq3_prepare_v3_fn prepare_v3;
    mulk_sq3_step_fn step;
    mulk_sq3_finalize_fn finalize;
    mulk_sq3_reset_fn reset;
    mulk_sq3_bind_text_fn bind_text;
    mulk_sq3_bind_i64_fn bind_int64;
    mulk_sq3_bind_f64_fn bind_double;
    mulk_sq3_bind_null_fn bind_null;
    mulk_sq3_col_count_fn column_count;
    mulk_sq3_col_type_fn column_type;
    mulk_sq3_col_name_fn column_name;
    mulk_sq3_col_text_fn column_text;
    mulk_sq3_col_bytes_fn column_bytes;
    mulk_sq3_col_i64_fn column_int64;
    mulk_sq3_col_f64_fn column_double;
    mulk_sq3_changes_fn changes;
    mulk_sq3_free_fn sq_free;
    mulk_sq3_errmsg_fn errmsg;
    mulk_sq3_clear_bindings_fn clear_bindings;
} MulkSq3Api;

MULK_SQ3_UNUSED static MulkSq3Api mulk_sq3_api;

typedef struct {
    int in_use;
    void* db;
} MulkSq3Conn;

typedef struct {
    int in_use;
    int64_t conn;
    void* stmt;
    int has_row;
} MulkSq3Stmt;

#define MULK_SQ3_MAX_CONNS 64
#define MULK_SQ3_MAX_STMTS 256
MULK_SQ3_UNUSED static MulkSq3Conn mulk_sq3_conns[MULK_SQ3_MAX_CONNS];
MULK_SQ3_UNUSED static MulkSq3Stmt mulk_sq3_stmts[MULK_SQ3_MAX_STMTS];
MULK_SQ3_UNUSED static _Thread_local char mulk_sq3_text_cache[16][512];
MULK_SQ3_UNUSED static _Thread_local char mulk_sq3_last_err[256];

#if defined(__unix__) || defined(__APPLE__)
MULK_SQ3_UNUSED static pthread_mutex_t mulk_sq3_mu = PTHREAD_MUTEX_INITIALIZER;
MULK_SQ3_UNUSED static inline void mulk_sq3_lock(void) { (void)pthread_mutex_lock(&mulk_sq3_mu); }
MULK_SQ3_UNUSED static inline void mulk_sq3_unlock(void) { (void)pthread_mutex_unlock(&mulk_sq3_mu); }
#elif defined(_WIN32)
MULK_SQ3_UNUSED static SRWLOCK mulk_sq3_mu = SRWLOCK_INIT;
MULK_SQ3_UNUSED static inline void mulk_sq3_lock(void) { AcquireSRWLockExclusive(&mulk_sq3_mu); }
MULK_SQ3_UNUSED static inline void mulk_sq3_unlock(void) { ReleaseSRWLockExclusive(&mulk_sq3_mu); }
#else
MULK_SQ3_UNUSED static inline void mulk_sq3_lock(void) {}
MULK_SQ3_UNUSED static inline void mulk_sq3_unlock(void) {}
#endif

#if defined(__unix__) || defined(__APPLE__)
#define MULK_SQ3_LIB_OPEN(name) dlopen((name), RTLD_LAZY)
#define MULK_SQ3_LIB_SYM(libp, name) dlsym((libp), (name))
#define MULK_SQ3_LIB_CLOSE(libp) ((void)dlclose(libp))
#elif defined(_WIN32)
#define MULK_SQ3_LIB_OPEN(name) ((void*)LoadLibraryA(name))
#define MULK_SQ3_LIB_SYM(libp, name) ((void*)(uintptr_t)GetProcAddress((HMODULE)(libp), (name)))
#define MULK_SQ3_LIB_CLOSE(libp) ((void)FreeLibrary((HMODULE)(libp)))
#endif

/* Resolve every entry point from `lib`. Returns 1 only if all functions this runtime calls
   without a NULL check were found; a partial library is rejected rather than crashing later. */
MULK_SQ3_UNUSED static inline int mulk_sq3_bind_api(void* lib) {
#if defined(MULK_SQ3_LIB_SYM)
    MulkSq3Api a;
    memset(&a, 0, sizeof(a));
    #define MULK_SQ3_SYM(field, fn_t, name) a.field = (fn_t)MULK_SQ3_LIB_SYM(lib, name)
    MULK_SQ3_SYM(open_v2, mulk_sq3_open_fn, "sqlite3_open_v2");
    MULK_SQ3_SYM(close, mulk_sq3_close_fn, "sqlite3_close");
    MULK_SQ3_SYM(exec, mulk_sq3_exec_fn, "sqlite3_exec");
    MULK_SQ3_SYM(prepare_v2, mulk_sq3_prepare_fn, "sqlite3_prepare_v2");
    MULK_SQ3_SYM(prepare_v3, mulk_sq3_prepare_v3_fn, "sqlite3_prepare_v3");
    MULK_SQ3_SYM(step, mulk_sq3_step_fn, "sqlite3_step");
    MULK_SQ3_SYM(finalize, mulk_sq3_finalize_fn, "sqlite3_finalize");
    MULK_SQ3_SYM(reset, mulk_sq3_reset_fn, "sqlite3_reset");
    MULK_SQ3_SYM(bind_text, mulk_sq3_bind_text_fn, "sqlite3_bind_text");
    MULK_SQ3_SYM(bind_int64, mulk_sq3_bind_i64_fn, "sqlite3_bind_int64");
    MULK_SQ3_SYM(bind_double, mulk_sq3_bind_f64_fn, "sqlite3_bind_double");
    MULK_SQ3_SYM(bind_null, mulk_sq3_bind_null_fn, "sqlite3_bind_null");
    MULK_SQ3_SYM(column_count, mulk_sq3_col_count_fn, "sqlite3_column_count");
    MULK_SQ3_SYM(column_type, mulk_sq3_col_type_fn, "sqlite3_column_type");
    MULK_SQ3_SYM(column_name, mulk_sq3_col_name_fn, "sqlite3_column_name");
    MULK_SQ3_SYM(column_text, mulk_sq3_col_text_fn, "sqlite3_column_text");
    MULK_SQ3_SYM(column_bytes, mulk_sq3_col_bytes_fn, "sqlite3_column_bytes");
    MULK_SQ3_SYM(column_int64, mulk_sq3_col_i64_fn, "sqlite3_column_int64");
    MULK_SQ3_SYM(column_double, mulk_sq3_col_f64_fn, "sqlite3_column_double");
    MULK_SQ3_SYM(changes, mulk_sq3_changes_fn, "sqlite3_changes");
    MULK_SQ3_SYM(sq_free, mulk_sq3_free_fn, "sqlite3_free");
    MULK_SQ3_SYM(errmsg, mulk_sq3_errmsg_fn, "sqlite3_errmsg");
    MULK_SQ3_SYM(clear_bindings, mulk_sq3_clear_bindings_fn, "sqlite3_clear_bindings");
    #undef MULK_SQ3_SYM
    if (!(a.open_v2 && a.close && a.exec && a.prepare_v2 && a.step && a.finalize &&
          a.bind_text && a.bind_int64 && a.bind_double && a.bind_null &&
          a.column_count && a.column_text && a.column_int64 && a.column_double)) {
        return 0;
    }
    a.loaded = 1;
    a.available = 1;
    a.lib = lib;
    mulk_sq3_api = a;
    return 1;
#else
    (void)lib;
    return 0;
#endif
}

MULK_SQ3_UNUSED static inline int mulk_sq3_ensure_loaded(void) {
    mulk_sq3_lock();
    if (mulk_sq3_api.loaded) {
        int avail = mulk_sq3_api.available;
        mulk_sq3_unlock();
        return avail;
    }
    mulk_sq3_api.loaded = 1;
#if defined(__APPLE__)
    const char* cands[] = { "libsqlite3.dylib", "/usr/lib/libsqlite3.dylib", NULL };
#elif defined(__linux__) || defined(__FreeBSD__)
    const char* cands[] = { "libsqlite3.so.0", "libsqlite3.so", "/usr/lib/x86_64-linux-gnu/libsqlite3.so.0", "/usr/lib/aarch64-linux-gnu/libsqlite3.so.0", "/usr/local/lib/libsqlite3.so", NULL };
#elif defined(_WIN32)
    /* libsqlite3-0.dll is the MSYS2/MinGW build, matching the toolchain that compiled us. */
    const char* cands[] = { "libsqlite3-0.dll", "sqlite3.dll", "winsqlite3.dll", NULL };
#else
    const char* cands[] = { NULL };
#endif
    /* MULK_SQLITE_TRACE=1 reports which library was chosen (or rejected) on stderr. */
    const char* trace = getenv("MULK_SQLITE_TRACE");
    int tracing = trace && trace[0] && trace[0] != '0';
#if defined(MULK_SQ3_LIB_OPEN)
    for (int i = 0; cands[i] != NULL; ++i) {
        void* lib = MULK_SQ3_LIB_OPEN(cands[i]);
        if (!lib) continue;
        if (mulk_sq3_bind_api(lib)) {
            if (tracing) fprintf(stderr, "mulk sqlite: loaded %s\n", cands[i]);
            mulk_sq3_unlock();
            return 1;
        }
        if (tracing) fprintf(stderr, "mulk sqlite: rejected %s (missing entry points)\n", cands[i]);
        MULK_SQ3_LIB_CLOSE(lib);
    }
#endif
    if (tracing) fprintf(stderr, "mulk sqlite: no usable libsqlite3 found\n");
    (void)cands;
    mulk_sq3_api.loaded = 1;
    mulk_sq3_api.available = 0;
    mulk_sq3_unlock();
    return 0;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_open(const char* path) {
    if (!mulk_sq3_ensure_loaded() || !path) return -1;
    mulk_sq3_lock();
    void* db = NULL;
    int rc = mulk_sq3_api.open_v2(path, &db, MULK_SQLITE_OPEN_READWRITE | MULK_SQLITE_OPEN_CREATE, NULL);
    if (rc != MULK_SQLITE_OK || !db) {
        if (db && mulk_sq3_api.errmsg) snprintf(mulk_sq3_last_err, 256, "%s", mulk_sq3_api.errmsg(db));
        if (db) mulk_sq3_api.close(db);
        mulk_sq3_unlock();
        return -1;
    }
    char* errmsg = NULL;
    mulk_sq3_api.exec(db, "PRAGMA foreign_keys = ON;", NULL, NULL, &errmsg);
    if (errmsg && mulk_sq3_api.sq_free) mulk_sq3_api.sq_free(errmsg);
    errmsg = NULL;
    mulk_sq3_api.exec(db, "PRAGMA busy_timeout = 5000;", NULL, NULL, &errmsg);
    if (errmsg && mulk_sq3_api.sq_free) mulk_sq3_api.sq_free(errmsg);
    for (int i = 0; i < MULK_SQ3_MAX_CONNS; ++i) {
        if (!mulk_sq3_conns[i].in_use) {
            mulk_sq3_conns[i].in_use = 1;
            mulk_sq3_conns[i].db = db;
            mulk_sq3_unlock();
            return (int64_t)i;
        }
    }
    mulk_sq3_api.close(db);
    mulk_sq3_unlock();
    return -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_close(int64_t h) {
    mulk_sq3_lock();
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use) {
        mulk_sq3_unlock();
        return -1;
    }
    for (int s = 0; s < MULK_SQ3_MAX_STMTS; ++s) {
        if (mulk_sq3_stmts[s].in_use && mulk_sq3_stmts[s].conn == h) {
            if (mulk_sq3_stmts[s].stmt) mulk_sq3_api.finalize(mulk_sq3_stmts[s].stmt);
            memset(&mulk_sq3_stmts[s], 0, sizeof(MulkSq3Stmt));
        }
    }
    mulk_sq3_api.close(mulk_sq3_conns[h].db);
    memset(&mulk_sq3_conns[h], 0, sizeof(MulkSq3Conn));
    mulk_sq3_unlock();
    return 0;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_exec(int64_t h, const char* sql) {
    mulk_sq3_lock();
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use || !sql) {
        mulk_sq3_unlock();
        return -1;
    }
    char* errmsg = NULL;
    int rc = mulk_sq3_api.exec(mulk_sq3_conns[h].db, sql, NULL, NULL, &errmsg);
    if (rc != MULK_SQLITE_OK) {
        if (errmsg) {
            snprintf(mulk_sq3_last_err, 256, "%s", errmsg);
            if (mulk_sq3_api.sq_free) mulk_sq3_api.sq_free(errmsg);
        }
        mulk_sq3_unlock();
        return -1;
    }
    int64_t ch = mulk_sq3_api.changes ? (int64_t)mulk_sq3_api.changes(mulk_sq3_conns[h].db) : 0;
    mulk_sq3_unlock();
    return ch;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_prepare_impl(int64_t h, const char* sql, int persistent) {
    mulk_sq3_lock();
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use || !sql) {
        mulk_sq3_unlock();
        return -1;
    }
    void* stmt = NULL;
    int rc;
    if (persistent && mulk_sq3_api.prepare_v3) {
        rc = mulk_sq3_api.prepare_v3(mulk_sq3_conns[h].db, sql, -1, MULK_SQLITE_PREPARE_PERSISTENT, &stmt, NULL);
    } else {
        rc = mulk_sq3_api.prepare_v2(mulk_sq3_conns[h].db, sql, -1, &stmt, NULL);
    }
    if (rc != MULK_SQLITE_OK || !stmt) {
        if (mulk_sq3_api.errmsg) snprintf(mulk_sq3_last_err, 256, "%s", mulk_sq3_api.errmsg(mulk_sq3_conns[h].db));
        mulk_sq3_unlock();
        return -1;
    }
    for (int i = 0; i < MULK_SQ3_MAX_STMTS; ++i) {
        if (!mulk_sq3_stmts[i].in_use) {
            memset(&mulk_sq3_stmts[i], 0, sizeof(MulkSq3Stmt));
            mulk_sq3_stmts[i].in_use = 1;
            mulk_sq3_stmts[i].conn = h;
            mulk_sq3_stmts[i].stmt = stmt;
            mulk_sq3_unlock();
            return (int64_t)i;
        }
    }
    mulk_sq3_api.finalize(stmt);
    mulk_sq3_unlock();
    return -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_prepare(int64_t h, const char* sql) {
    return mulk_sq3_prepare_impl(h, sql, 0);
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_prepare_persistent(int64_t h, const char* sql) {
    return mulk_sq3_prepare_impl(h, sql, 1);
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_str(int64_t st, int64_t pos1, const char* val) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return -1; }
    int rc = !val
        ? mulk_sq3_api.bind_null(mulk_sq3_stmts[st].stmt, (int)pos1)
        : mulk_sq3_api.bind_text(mulk_sq3_stmts[st].stmt, (int)pos1, val, -1, MULK_SQLITE_TRANSIENT);
    mulk_sq3_unlock();
    return rc == 0 ? 0 : -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_str_static(int64_t st, int64_t pos1, const char* val) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return -1; }
    int rc = !val
        ? mulk_sq3_api.bind_null(mulk_sq3_stmts[st].stmt, (int)pos1)
        : mulk_sq3_api.bind_text(mulk_sq3_stmts[st].stmt, (int)pos1, val, (int)strlen(val), MULK_SQLITE_STATIC);
    mulk_sq3_unlock();
    return rc == 0 ? 0 : -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_i64(int64_t st, int64_t pos1, int64_t val) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return -1; }
    int rc = mulk_sq3_api.bind_int64(mulk_sq3_stmts[st].stmt, (int)pos1, val);
    mulk_sq3_unlock();
    return rc == 0 ? 0 : -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_f64(int64_t st, int64_t pos1, double val) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return -1; }
    int rc = mulk_sq3_api.bind_double(mulk_sq3_stmts[st].stmt, (int)pos1, val);
    mulk_sq3_unlock();
    return rc == 0 ? 0 : -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_null(int64_t st, int64_t pos1) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return -1; }
    int rc = mulk_sq3_api.bind_null(mulk_sq3_stmts[st].stmt, (int)pos1);
    mulk_sq3_unlock();
    return rc == 0 ? 0 : -1;
}

/* Returns 1 if row ready, 0 if DONE, -1 on SQL error (FK/CHECK/UNIQUE violation) */
MULK_SQ3_UNUSED static inline int64_t mulk_sq3_step(int64_t st) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return -1; }
    int rc = mulk_sq3_api.step(mulk_sq3_stmts[st].stmt);
    if (rc == MULK_SQLITE_ROW) {
        mulk_sq3_stmts[st].has_row = 1;
        mulk_sq3_unlock();
        return 1;
    }
    mulk_sq3_stmts[st].has_row = 0;
    if (rc == MULK_SQLITE_DONE) { mulk_sq3_unlock(); return 0; }
    if (mulk_sq3_api.errmsg) {
        snprintf(mulk_sq3_last_err, 256, "%s", mulk_sq3_api.errmsg(mulk_sq3_conns[mulk_sq3_stmts[st].conn].db));
    }
    mulk_sq3_unlock();
    return -1;
}

static inline void mulk_sq3_col_copy_str_unlocked(int64_t st, int64_t col0, char* out, size_t cap) {
    if (!out || cap == 0u) return;
    out[0] = '\0';
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) return;
    const unsigned char* txt = mulk_sq3_api.column_text(mulk_sq3_stmts[st].stmt, (int)col0);
    if (!txt) return;
    size_t len = mulk_sq3_api.column_bytes
        ? (size_t)mulk_sq3_api.column_bytes(mulk_sq3_stmts[st].stmt, (int)col0)
        : strlen((const char*)txt);
    if (len >= cap) len = cap - 1u;
    if (len > 0u) memcpy(out, txt, len);
    out[len] = '\0';
}

MULK_SQ3_UNUSED static inline void mulk_sq3_col_copy_str(int64_t st, int64_t col0, char* out, size_t cap) {
    mulk_sq3_lock();
    mulk_sq3_col_copy_str_unlocked(st, col0, out, cap);
    mulk_sq3_unlock();
}

MULK_SQ3_UNUSED static inline const char* mulk_sq3_col_str(int64_t st, int64_t col0) {
    if (col0 < 0 || col0 >= 16) return "";
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) {
        mulk_sq3_unlock();
        return "";
    }
    mulk_sq3_col_copy_str_unlocked(st, col0, mulk_sq3_text_cache[col0], 512u);
    mulk_sq3_unlock();
    return mulk_sq3_text_cache[col0];
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_col_i64(int64_t st, int64_t col0) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) {
        mulk_sq3_unlock();
        return 0;
    }
    int64_t v = mulk_sq3_api.column_int64(mulk_sq3_stmts[st].stmt, (int)col0);
    mulk_sq3_unlock();
    return v;
}

MULK_SQ3_UNUSED static inline double mulk_sq3_col_f64(int64_t st, int64_t col0) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) {
        mulk_sq3_unlock();
        return 0.0;
    }
    double v = mulk_sq3_api.column_double(mulk_sq3_stmts[st].stmt, (int)col0);
    mulk_sq3_unlock();
    return v;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_changes(int64_t h) {
    mulk_sq3_lock();
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use) { mulk_sq3_unlock(); return 0; }
    int64_t ch = mulk_sq3_api.changes ? (int64_t)mulk_sq3_api.changes(mulk_sq3_conns[h].db) : 0;
    mulk_sq3_unlock();
    return ch;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_reset(int64_t st) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].stmt) {
        mulk_sq3_unlock();
        return -1;
    }
    mulk_sq3_stmts[st].has_row = 0;
    int ok = (mulk_sq3_api.reset && mulk_sq3_api.reset(mulk_sq3_stmts[st].stmt) == MULK_SQLITE_OK);
    mulk_sq3_unlock();
    return ok ? 0 : -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_finish(int64_t st) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) {
        mulk_sq3_unlock();
        return -1;
    }
    if (mulk_sq3_stmts[st].stmt) mulk_sq3_api.finalize(mulk_sq3_stmts[st].stmt);
    memset(&mulk_sq3_stmts[st], 0, sizeof(MulkSq3Stmt));
    mulk_sq3_unlock();
    return 0;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_exec_kv_insert(
    int64_t st, const char* tbl, const char* key, const char* val, int64_t amount
) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return -1; }
    void* s = mulk_sq3_stmts[st].stmt;
    mulk_sq3_api.bind_text(s, 1, tbl, (int)strlen(tbl), MULK_SQLITE_STATIC);
    mulk_sq3_api.bind_text(s, 2, key, (int)strlen(key), MULK_SQLITE_STATIC);
    mulk_sq3_api.bind_text(s, 3, val, (int)strlen(val), MULK_SQLITE_STATIC);
    mulk_sq3_api.bind_int64(s, 4, amount);
    int rc = mulk_sq3_api.step(s);
    if (mulk_sq3_api.reset) mulk_sq3_api.reset(s);
    if (rc == MULK_SQLITE_DONE || rc == MULK_SQLITE_ROW) { mulk_sq3_unlock(); return 1; }
    if (mulk_sq3_api.errmsg) {
        snprintf(mulk_sq3_last_err, 256, "%s", mulk_sq3_api.errmsg(mulk_sq3_conns[mulk_sq3_stmts[st].conn].db));
    }
    mulk_sq3_unlock();
    return -1;
}

static inline void mulk_sq3_col_copy_dyn_unlocked(
    int64_t st, int64_t col0, char** out_ptr, size_t* out_cap
) {
    if (!out_ptr || !out_cap) return;
    if (!*out_ptr) {
        *out_ptr = (char*)malloc(1024u);
        if (!*out_ptr) return;
        *out_cap = 1024u;
    }
    (*out_ptr)[0] = '\0';
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) return;
    const unsigned char* txt = mulk_sq3_api.column_text(mulk_sq3_stmts[st].stmt, (int)col0);
    if (!txt) return;
    size_t len = mulk_sq3_api.column_bytes
        ? (size_t)mulk_sq3_api.column_bytes(mulk_sq3_stmts[st].stmt, (int)col0)
        : strlen((const char*)txt);
    size_t need = len + 1u;
    if (need > *out_cap) {
        size_t ncap = (*out_cap > 0u) ? *out_cap : 1024u;
        while (ncap < need && ncap < ((size_t)32u << 20)) ncap *= 2u;
        if (ncap < need) ncap = need;
        char* nb = (char*)realloc(*out_ptr, ncap);
        if (!nb) return;
        *out_ptr = nb;
        *out_cap = ncap;
    }
    if (len > 0u) memcpy(*out_ptr, txt, len);
    (*out_ptr)[len] = '\0';
}

MULK_SQ3_UNUSED static inline void mulk_sq3_col_copy_dyn(
    int64_t st, int64_t col0, char** out_ptr, size_t* out_cap
) {
    mulk_sq3_lock();
    mulk_sq3_col_copy_dyn_unlocked(st, col0, out_ptr, out_cap);
    mulk_sq3_unlock();
}

MULK_SQ3_UNUSED static inline void mulk_sq3_exec_kv_find_dyn(
    int64_t st, const char* tbl, const char* key, char** out_ptr, size_t* out_cap
) {
    if (!out_ptr || !out_cap) return;
    if (!*out_ptr) {
        *out_ptr = (char*)malloc(1024u);
        if (!*out_ptr) return;
        *out_cap = 1024u;
    }
    (*out_ptr)[0] = '\0';
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return; }
    void* s = mulk_sq3_stmts[st].stmt;
    if (tbl) {
        mulk_sq3_api.bind_text(s, 1, tbl, (int)strlen(tbl), MULK_SQLITE_STATIC);
        mulk_sq3_api.bind_text(s, 2, key, (int)strlen(key), MULK_SQLITE_STATIC);
    } else {
        mulk_sq3_api.bind_text(s, 1, key, (int)strlen(key), MULK_SQLITE_STATIC);
    }
    if (mulk_sq3_api.step(s) == MULK_SQLITE_ROW) {
        const unsigned char* txt = mulk_sq3_api.column_text(s, 0);
        if (txt) {
            size_t len = mulk_sq3_api.column_bytes
                ? (size_t)mulk_sq3_api.column_bytes(s, 0)
                : strlen((const char*)txt);
            size_t need = len + 1u;
            if (need > *out_cap) {
                size_t ncap = (*out_cap > 0u) ? *out_cap : 1024u;
                while (ncap < need && ncap < ((size_t)32u << 20)) ncap *= 2u;
                if (ncap < need) ncap = need;
                char* nb = (char*)realloc(*out_ptr, ncap);
                if (!nb) {
                    if (mulk_sq3_api.reset) mulk_sq3_api.reset(s);
                    mulk_sq3_unlock();
                    return;
                }
                *out_ptr = nb;
                *out_cap = ncap;
            }
            if (len > 0u) memcpy(*out_ptr, txt, len);
            (*out_ptr)[len] = '\0';
        }
    }
    if (mulk_sq3_api.reset) mulk_sq3_api.reset(s);
    mulk_sq3_unlock();
}

MULK_SQ3_UNUSED static inline void mulk_sq3_exec_kv_find(
    int64_t st, const char* tbl, const char* key, char* out, size_t cap
) {
    out[0] = '\0';
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) { mulk_sq3_unlock(); return; }
    void* s = mulk_sq3_stmts[st].stmt;
    if (tbl) {
        mulk_sq3_api.bind_text(s, 1, tbl, (int)strlen(tbl), MULK_SQLITE_STATIC);
        mulk_sq3_api.bind_text(s, 2, key, (int)strlen(key), MULK_SQLITE_STATIC);
    } else {
        mulk_sq3_api.bind_text(s, 1, key, (int)strlen(key), MULK_SQLITE_STATIC);
    }
    if (mulk_sq3_api.step(s) == MULK_SQLITE_ROW) {
        const unsigned char* txt = mulk_sq3_api.column_text(s, 0);
        if (txt) {
            size_t len = mulk_sq3_api.column_bytes
                ? (size_t)mulk_sq3_api.column_bytes(s, 0)
                : strlen((const char*)txt);
            if (len >= cap) len = cap - 1u;
            if (len > 0u) memcpy(out, txt, len);
            out[len] = '\0';
        }
    }
    if (mulk_sq3_api.reset) mulk_sq3_api.reset(s);
    mulk_sq3_unlock();
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_col_count(int64_t st) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].stmt) {
        mulk_sq3_unlock();
        return 0;
    }
    int64_t n = mulk_sq3_api.column_count ? (int64_t)mulk_sq3_api.column_count(mulk_sq3_stmts[st].stmt) : 0;
    mulk_sq3_unlock();
    return n;
}

MULK_SQ3_UNUSED static inline const char* mulk_sq3_col_name(int64_t st, int64_t col0) {
    if (col0 < 0) return "";
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].stmt) {
        mulk_sq3_unlock();
        return "";
    }
    const char* nm = mulk_sq3_api.column_name ? mulk_sq3_api.column_name(mulk_sq3_stmts[st].stmt, (int)col0) : NULL;
    mulk_sq3_unlock();
    return nm ? nm : "";
}

MULK_SQ3_UNUSED static inline int mulk_sq3_col_is_null(int64_t st, int64_t col0) {
    if (col0 < 0) return 1;
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) {
        mulk_sq3_unlock();
        return 1;
    }
    int is_null = mulk_sq3_api.column_type
        ? (mulk_sq3_api.column_type(mulk_sq3_stmts[st].stmt, (int)col0) == 5 ? 1 : 0)
        : (mulk_sq3_api.column_text(mulk_sq3_stmts[st].stmt, (int)col0) == NULL ? 1 : 0);
    mulk_sq3_unlock();
    return is_null;
}

MULK_SQ3_UNUSED static _Thread_local char* mulk_sq3_dyn_cols[16] = {0};
MULK_SQ3_UNUSED static _Thread_local size_t mulk_sq3_dyn_caps[16] = {0};

MULK_SQ3_UNUSED static inline const char* mulk_sq3_col_str_dyn(int64_t st, int64_t col0) {
    if (col0 < 0) return "";
    size_t slot = (size_t)(col0 & 15);
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) {
        mulk_sq3_unlock();
        return "";
    }
    mulk_sq3_col_copy_dyn_unlocked(st, col0, &mulk_sq3_dyn_cols[slot], &mulk_sq3_dyn_caps[slot]);
    mulk_sq3_unlock();
    return mulk_sq3_dyn_cols[slot] ? mulk_sq3_dyn_cols[slot] : "";
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_clear_bindings(int64_t st) {
    mulk_sq3_lock();
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].stmt) {
        mulk_sq3_unlock();
        return -1;
    }
    int ok = (!mulk_sq3_api.clear_bindings || mulk_sq3_api.clear_bindings(mulk_sq3_stmts[st].stmt) == MULK_SQLITE_OK);
    mulk_sq3_unlock();
    return ok ? 0 : -1;
}

MULK_SQ3_UNUSED static inline const char* mulk_sq3_last_error(void) {
    return mulk_sq3_last_err;
}

#endif
