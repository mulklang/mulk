// std/db/sqlite_driver_rt.h
// Zero-Cargo-Dependency Genuine Embedded SQLite3 Driver via POSIX dlopen("libsqlite3")
// Supports prepared statements, parameter binding, JOINs, CTEs, CHECK, FOREIGN KEYs & SAVEPOINTs
#ifndef MULK_SQLITE_DRIVER_RT_H
#define MULK_SQLITE_DRIVER_RT_H

#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__unix__) || defined(__APPLE__)
#include <dlfcn.h>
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
#define MULK_SQLITE_TRANSIENT ((void (*)(void*))-1)

typedef int (*mulk_sq3_open_fn)(const char*, void**, int, const char*);
typedef int (*mulk_sq3_close_fn)(void*);
typedef int (*mulk_sq3_exec_fn)(void*, const char*, void*, void*, char**);
typedef int (*mulk_sq3_prepare_fn)(void*, const char*, int, void**, const char**);
typedef int (*mulk_sq3_step_fn)(void*);
typedef int (*mulk_sq3_finalize_fn)(void*);
typedef int (*mulk_sq3_reset_fn)(void*);
typedef int (*mulk_sq3_bind_text_fn)(void*, int, const char*, int, void (*)(void*));
typedef int (*mulk_sq3_bind_i64_fn)(void*, int, int64_t);
typedef int (*mulk_sq3_bind_f64_fn)(void*, int, double);
typedef int (*mulk_sq3_bind_null_fn)(void*, int);
typedef int (*mulk_sq3_col_count_fn)(void*);
typedef const unsigned char* (*mulk_sq3_col_text_fn)(void*, int);
typedef int64_t (*mulk_sq3_col_i64_fn)(void*, int);
typedef double (*mulk_sq3_col_f64_fn)(void*, int);
typedef int (*mulk_sq3_changes_fn)(void*);
typedef void (*mulk_sq3_free_fn)(void*);
typedef const char* (*mulk_sq3_errmsg_fn)(void*);

typedef struct {
    int loaded;
    int available;
    void* lib;
    mulk_sq3_open_fn open_v2;
    mulk_sq3_close_fn close;
    mulk_sq3_exec_fn exec;
    mulk_sq3_prepare_fn prepare_v2;
    mulk_sq3_step_fn step;
    mulk_sq3_finalize_fn finalize;
    mulk_sq3_reset_fn reset;
    mulk_sq3_bind_text_fn bind_text;
    mulk_sq3_bind_i64_fn bind_int64;
    mulk_sq3_bind_f64_fn bind_double;
    mulk_sq3_bind_null_fn bind_null;
    mulk_sq3_col_count_fn column_count;
    mulk_sq3_col_text_fn column_text;
    mulk_sq3_col_i64_fn column_int64;
    mulk_sq3_col_f64_fn column_double;
    mulk_sq3_changes_fn changes;
    mulk_sq3_free_fn sq_free;
    mulk_sq3_errmsg_fn errmsg;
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
    char text_cache[16][512];
} MulkSq3Stmt;

#define MULK_SQ3_MAX_CONNS 16
#define MULK_SQ3_MAX_STMTS 32
MULK_SQ3_UNUSED static MulkSq3Conn mulk_sq3_conns[MULK_SQ3_MAX_CONNS];
MULK_SQ3_UNUSED static MulkSq3Stmt mulk_sq3_stmts[MULK_SQ3_MAX_STMTS];
MULK_SQ3_UNUSED static char mulk_sq3_last_err[256];

MULK_SQ3_UNUSED static inline int mulk_sq3_ensure_loaded(void) {
    if (mulk_sq3_api.loaded) return mulk_sq3_api.available;
    mulk_sq3_api.loaded = 1;
#if defined(__APPLE__)
    const char* cands[] = { "libsqlite3.dylib", "/usr/lib/libsqlite3.dylib", NULL };
#elif defined(__linux__)
    const char* cands[] = { "libsqlite3.so.0", "libsqlite3.so", "/usr/lib/x86_64-linux-gnu/libsqlite3.so.0", "/usr/lib/aarch64-linux-gnu/libsqlite3.so.0", NULL };
#else
    const char* cands[] = { NULL };
#endif
    void* lib = NULL;
#if defined(__unix__) || defined(__APPLE__)
    for (int i = 0; cands[i] != NULL; ++i) {
        lib = dlopen(cands[i], RTLD_LAZY);
        if (lib) break;
    }
    if (lib) {
        mulk_sq3_api.lib = lib;
        mulk_sq3_api.open_v2 = (mulk_sq3_open_fn)dlsym(lib, "sqlite3_open_v2");
        mulk_sq3_api.close = (mulk_sq3_close_fn)dlsym(lib, "sqlite3_close");
        mulk_sq3_api.exec = (mulk_sq3_exec_fn)dlsym(lib, "sqlite3_exec");
        mulk_sq3_api.prepare_v2 = (mulk_sq3_prepare_fn)dlsym(lib, "sqlite3_prepare_v2");
        mulk_sq3_api.step = (mulk_sq3_step_fn)dlsym(lib, "sqlite3_step");
        mulk_sq3_api.finalize = (mulk_sq3_finalize_fn)dlsym(lib, "sqlite3_finalize");
        mulk_sq3_api.reset = (mulk_sq3_reset_fn)dlsym(lib, "sqlite3_reset");
        mulk_sq3_api.bind_text = (mulk_sq3_bind_text_fn)dlsym(lib, "sqlite3_bind_text");
        mulk_sq3_api.bind_int64 = (mulk_sq3_bind_i64_fn)dlsym(lib, "sqlite3_bind_int64");
        mulk_sq3_api.bind_double = (mulk_sq3_bind_f64_fn)dlsym(lib, "sqlite3_bind_double");
        mulk_sq3_api.bind_null = (mulk_sq3_bind_null_fn)dlsym(lib, "sqlite3_bind_null");
        mulk_sq3_api.column_count = (mulk_sq3_col_count_fn)dlsym(lib, "sqlite3_column_count");
        mulk_sq3_api.column_text = (mulk_sq3_col_text_fn)dlsym(lib, "sqlite3_column_text");
        mulk_sq3_api.column_int64 = (mulk_sq3_col_i64_fn)dlsym(lib, "sqlite3_column_int64");
        mulk_sq3_api.column_double = (mulk_sq3_col_f64_fn)dlsym(lib, "sqlite3_column_double");
        mulk_sq3_api.changes = (mulk_sq3_changes_fn)dlsym(lib, "sqlite3_changes");
        mulk_sq3_api.sq_free = (mulk_sq3_free_fn)dlsym(lib, "sqlite3_free");
        mulk_sq3_api.errmsg = (mulk_sq3_errmsg_fn)dlsym(lib, "sqlite3_errmsg");
        mulk_sq3_api.available = (mulk_sq3_api.open_v2 && mulk_sq3_api.prepare_v2 && mulk_sq3_api.step && mulk_sq3_api.finalize) ? 1 : 0;
    }
#else
    (void)cands;
#endif
    return mulk_sq3_api.available;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_open(const char* path) {
    if (!mulk_sq3_ensure_loaded() || !path) return -1;
    void* db = NULL;
    int rc = mulk_sq3_api.open_v2(path, &db, MULK_SQLITE_OPEN_READWRITE | MULK_SQLITE_OPEN_CREATE, NULL);
    if (rc != MULK_SQLITE_OK || !db) {
        if (db && mulk_sq3_api.errmsg) snprintf(mulk_sq3_last_err, 256, "%s", mulk_sq3_api.errmsg(db));
        if (db) mulk_sq3_api.close(db);
        return -1;
    }
    char* errmsg = NULL;
    mulk_sq3_api.exec(db, "PRAGMA foreign_keys = ON;", NULL, NULL, &errmsg);
    if (errmsg && mulk_sq3_api.sq_free) mulk_sq3_api.sq_free(errmsg);
    for (int i = 0; i < MULK_SQ3_MAX_CONNS; ++i) {
        if (!mulk_sq3_conns[i].in_use) {
            mulk_sq3_conns[i].in_use = 1;
            mulk_sq3_conns[i].db = db;
            return (int64_t)i;
        }
    }
    mulk_sq3_api.close(db);
    return -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_close(int64_t h) {
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use) return -1;
    for (int s = 0; s < MULK_SQ3_MAX_STMTS; ++s) {
        if (mulk_sq3_stmts[s].in_use && mulk_sq3_stmts[s].conn == h) {
            if (mulk_sq3_stmts[s].stmt) mulk_sq3_api.finalize(mulk_sq3_stmts[s].stmt);
            memset(&mulk_sq3_stmts[s], 0, sizeof(MulkSq3Stmt));
        }
    }
    mulk_sq3_api.close(mulk_sq3_conns[h].db);
    memset(&mulk_sq3_conns[h], 0, sizeof(MulkSq3Conn));
    return 0;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_exec(int64_t h, const char* sql) {
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use || !sql) return -1;
    char* errmsg = NULL;
    int rc = mulk_sq3_api.exec(mulk_sq3_conns[h].db, sql, NULL, NULL, &errmsg);
    if (rc != MULK_SQLITE_OK) {
        if (errmsg) {
            snprintf(mulk_sq3_last_err, 256, "%s", errmsg);
            if (mulk_sq3_api.sq_free) mulk_sq3_api.sq_free(errmsg);
        }
        return -1;
    }
    return mulk_sq3_api.changes ? (int64_t)mulk_sq3_api.changes(mulk_sq3_conns[h].db) : 0;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_prepare(int64_t h, const char* sql) {
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use || !sql) return -1;
    void* stmt = NULL;
    int rc = mulk_sq3_api.prepare_v2(mulk_sq3_conns[h].db, sql, -1, &stmt, NULL);
    if (rc != MULK_SQLITE_OK || !stmt) {
        if (mulk_sq3_api.errmsg) snprintf(mulk_sq3_last_err, 256, "%s", mulk_sq3_api.errmsg(mulk_sq3_conns[h].db));
        return -1;
    }
    for (int i = 0; i < MULK_SQ3_MAX_STMTS; ++i) {
        if (!mulk_sq3_stmts[i].in_use) {
            memset(&mulk_sq3_stmts[i], 0, sizeof(MulkSq3Stmt));
            mulk_sq3_stmts[i].in_use = 1;
            mulk_sq3_stmts[i].conn = h;
            mulk_sq3_stmts[i].stmt = stmt;
            return (int64_t)i;
        }
    }
    mulk_sq3_api.finalize(stmt);
    return -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_str(int64_t st, int64_t pos1, const char* val) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) return -1;
    if (!val) return mulk_sq3_api.bind_null(mulk_sq3_stmts[st].stmt, (int)pos1) == 0 ? 0 : -1;
    return mulk_sq3_api.bind_text(mulk_sq3_stmts[st].stmt, (int)pos1, val, -1, MULK_SQLITE_TRANSIENT) == 0 ? 0 : -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_i64(int64_t st, int64_t pos1, int64_t val) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) return -1;
    return mulk_sq3_api.bind_int64(mulk_sq3_stmts[st].stmt, (int)pos1, val) == 0 ? 0 : -1;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_bind_f64(int64_t st, int64_t pos1, double val) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) return -1;
    return mulk_sq3_api.bind_double(mulk_sq3_stmts[st].stmt, (int)pos1, val) == 0 ? 0 : -1;
}

/* Returns 1 if row ready, 0 if DONE, -1 on SQL error (FK/CHECK/UNIQUE violation) */
MULK_SQ3_UNUSED static inline int64_t mulk_sq3_step(int64_t st) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) return -1;
    int rc = mulk_sq3_api.step(mulk_sq3_stmts[st].stmt);
    if (rc == MULK_SQLITE_ROW) {
        mulk_sq3_stmts[st].has_row = 1;
        return 1;
    }
    mulk_sq3_stmts[st].has_row = 0;
    if (rc == MULK_SQLITE_DONE) return 0;
    if (mulk_sq3_api.errmsg) {
        snprintf(mulk_sq3_last_err, 256, "%s", mulk_sq3_api.errmsg(mulk_sq3_conns[mulk_sq3_stmts[st].conn].db));
    }
    return -1;
}

MULK_SQ3_UNUSED static inline const char* mulk_sq3_col_str(int64_t st, int64_t col0) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) return "";
    if (col0 < 0 || col0 >= 16) return "";
    const unsigned char* txt = mulk_sq3_api.column_text(mulk_sq3_stmts[st].stmt, (int)col0);
    if (!txt) return "";
    snprintf(mulk_sq3_stmts[st].text_cache[col0], 512, "%s", (const char*)txt);
    return mulk_sq3_stmts[st].text_cache[col0];
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_col_i64(int64_t st, int64_t col0) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) return 0;
    return mulk_sq3_api.column_int64(mulk_sq3_stmts[st].stmt, (int)col0);
}

MULK_SQ3_UNUSED static inline double mulk_sq3_col_f64(int64_t st, int64_t col0) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use || !mulk_sq3_stmts[st].has_row) return 0.0;
    return mulk_sq3_api.column_double(mulk_sq3_stmts[st].stmt, (int)col0);
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_changes(int64_t h) {
    if (h < 0 || h >= MULK_SQ3_MAX_CONNS || !mulk_sq3_conns[h].in_use) return 0;
    return mulk_sq3_api.changes ? (int64_t)mulk_sq3_api.changes(mulk_sq3_conns[h].db) : 0;
}

MULK_SQ3_UNUSED static inline int64_t mulk_sq3_finish(int64_t st) {
    if (st < 0 || st >= MULK_SQ3_MAX_STMTS || !mulk_sq3_stmts[st].in_use) return -1;
    if (mulk_sq3_stmts[st].stmt) mulk_sq3_api.finalize(mulk_sq3_stmts[st].stmt);
    memset(&mulk_sq3_stmts[st], 0, sizeof(MulkSq3Stmt));
    return 0;
}

MULK_SQ3_UNUSED static inline const char* mulk_sq3_last_error(void) {
    return mulk_sq3_last_err;
}

#endif
