// std/data/sqlite_rt.h
// Compatibility SQLite KV/SQL runtime backed directly by genuine `libsqlite3` via `std/db/sqlite_driver_rt.h`
#ifndef MULK_SQLITE_RT_H
#define MULK_SQLITE_RT_H

#include "std/db/sqlite_driver_rt.h"
#include <ctype.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_SQ_UNUSED __attribute__((unused))
#else
#define MULK_SQ_UNUSED
#endif

#define MULK_SQLITE_MAX_DBS 64

typedef struct MulkSqliteDb {
    bool open;
    int64_t sq3;
    int64_t st_insert;
    int64_t st_count;
    int64_t st_count_tbl;
    int64_t st_find;
    int64_t st_find_tbl;
    int64_t st_sum;
    char* last_query_str;
    size_t last_query_cap;
} MulkSqliteDb;

static MulkSqliteDb mulk_sqlite_dbs[MULK_SQLITE_MAX_DBS];

#if defined(__unix__) || defined(__APPLE__)
MULK_SQ_UNUSED static pthread_mutex_t mulk_sqlite_mu = PTHREAD_MUTEX_INITIALIZER;
MULK_SQ_UNUSED static inline void mulk_sqlite_lock(void) { (void)pthread_mutex_lock(&mulk_sqlite_mu); }
MULK_SQ_UNUSED static inline void mulk_sqlite_unlock(void) { (void)pthread_mutex_unlock(&mulk_sqlite_mu); }
#elif defined(_WIN32)
MULK_SQ_UNUSED static SRWLOCK mulk_sqlite_mu = SRWLOCK_INIT;
MULK_SQ_UNUSED static inline void mulk_sqlite_lock(void) { AcquireSRWLockExclusive(&mulk_sqlite_mu); }
MULK_SQ_UNUSED static inline void mulk_sqlite_unlock(void) { ReleaseSRWLockExclusive(&mulk_sqlite_mu); }
#else
MULK_SQ_UNUSED static inline void mulk_sqlite_lock(void) {}
MULK_SQ_UNUSED static inline void mulk_sqlite_unlock(void) {}
#endif

enum { MULK_SQ_FIND_TLS_SLOTS = 16 };
MULK_SQ_UNUSED static _Thread_local char* mulk_sq_find_tls_bufs[MULK_SQ_FIND_TLS_SLOTS] = {0};
MULK_SQ_UNUSED static _Thread_local size_t mulk_sq_find_tls_caps[MULK_SQ_FIND_TLS_SLOTS] = {0};
MULK_SQ_UNUSED static _Thread_local size_t mulk_sq_find_tls_idx = 0u;

MULK_SQ_UNUSED static inline const char* mulk_sq_copy_to_tls(const char* src) {
    if (!src || !src[0]) return "";
    size_t slot = mulk_sq_find_tls_idx;
    mulk_sq_find_tls_idx = (slot + 1u) % (size_t)MULK_SQ_FIND_TLS_SLOTS;
    size_t len = strlen(src);
    size_t need = len + 1u;
    if (need > mulk_sq_find_tls_caps[slot]) {
        size_t ncap = mulk_sq_find_tls_caps[slot] ? mulk_sq_find_tls_caps[slot] : 1024u;
        while (ncap < need && ncap < ((size_t)32u << 20)) ncap *= 2u;
        if (ncap < need) ncap = need;
        char* nb = (char*)realloc(mulk_sq_find_tls_bufs[slot], ncap);
        if (!nb) return "";
        mulk_sq_find_tls_bufs[slot] = nb;
        mulk_sq_find_tls_caps[slot] = ncap;
    }
    memcpy(mulk_sq_find_tls_bufs[slot], src, need);
    return mulk_sq_find_tls_bufs[slot];
}

MULK_SQ_UNUSED static inline int mulk_sq_strncasecmp(const char* a, const char* b, size_t n) {
    for (size_t i = 0; i < n; ++i) {
        unsigned char ca = (unsigned char)a[i];
        unsigned char cb = (unsigned char)b[i];
        if (!ca && !cb) return 0;
        if (!ca) return -1;
        if (!cb) return 1;
        if (ca >= 'A' && ca <= 'Z') ca = (unsigned char)(ca + ('a' - 'A'));
        if (cb >= 'A' && cb <= 'Z') cb = (unsigned char)(cb + ('a' - 'A'));
        if (ca != cb) return (int)ca - (int)cb;
    }
    return 0;
}

MULK_SQ_UNUSED static inline const char* mulk_sq_strcasestr(const char* hay, const char* needle) {
    if (!hay || !needle || !*needle) return hay;
    size_t nl = strlen(needle);
    for (const char* p = hay; *p; ++p) {
        if (mulk_sq_strncasecmp(p, needle, nl) == 0) return p;
    }
    return NULL;
}

MULK_SQ_UNUSED static inline MulkSqliteDb* mulk_sqlite_slot(int64_t handle) {
    int64_t idx = handle - 1;
    if (idx < 0 || idx >= MULK_SQLITE_MAX_DBS || !mulk_sqlite_dbs[idx].open) return NULL;
    return &mulk_sqlite_dbs[idx];
}

MULK_SQ_UNUSED static inline void mulk_sq_extract_quoted(const char* start, char* out, size_t cap) {
    out[0] = '\0';
    if (!start) return;
    const char* q1 = strchr(start, '\'');
    const char* q2 = q1 ? strchr(q1 + 1, '\'') : NULL;
    if (q1 && q2) {
        size_t len = (size_t)(q2 - q1 - 1);
        if (len >= cap) len = cap - 1;
        memcpy(out, q1 + 1, len);
        out[len] = '\0';
    }
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_open(const char* path) {
    mulk_sqlite_lock();
    int slot = -1;
    for (int i = 0; i < MULK_SQLITE_MAX_DBS; ++i) {
        if (!mulk_sqlite_dbs[i].open) { slot = i; break; }
    }
    if (slot < 0) { mulk_sqlite_unlock(); return -1; }
    int64_t sq3 = mulk_sq3_open(path && path[0] ? path : ":memory:");
    if (sq3 < 0) { mulk_sqlite_unlock(); return -1; }
    if (mulk_sq3_exec(sq3, "CREATE TABLE IF NOT EXISTS _mulk_kv (tbl TEXT NOT NULL, col_key TEXT NOT NULL, col_val TEXT NOT NULL, amount INTEGER NOT NULL DEFAULT 0);") < 0) {
        mulk_sq3_close(sq3);
        mulk_sqlite_unlock();
        return -1;
    }
    MulkSqliteDb* db = &mulk_sqlite_dbs[slot];
    if (db->last_query_str) free(db->last_query_str);
    memset(db, 0, sizeof(MulkSqliteDb));
    db->open = true;
    db->sq3 = sq3;
    db->st_insert = -1;
    db->st_count = -1;
    db->st_count_tbl = -1;
    db->st_find = -1;
    db->st_find_tbl = -1;
    db->st_sum = -1;
    (void)mulk_sq3_exec(sq3, "PRAGMA temp_store=MEMORY;");
    mulk_sqlite_unlock();
    return (int64_t)(slot + 1);
}

static inline int64_t mulk_sqlite_insert_kv_unlocked(
    int64_t handle, const char* table, const char* key, const char* val, int64_t amount
) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) return -1;
    if (db->st_insert < 0) {
        db->st_insert = mulk_sq3_prepare_persistent(
            db->sq3,
            "INSERT INTO _mulk_kv (tbl, col_key, col_val, amount) VALUES (?1, ?2, ?3, ?4);"
        );
        if (db->st_insert < 0) return -1;
    }
    int64_t st = db->st_insert;
    return mulk_sq3_exec_kv_insert(st, table ? table : "default", key ? key : "", val ? val : "", amount);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_insert_kv(
    int64_t handle, const char* table, const char* key, const char* val, int64_t amount
) {
    mulk_sqlite_lock();
    int64_t rc = mulk_sqlite_insert_kv_unlocked(handle, table, key, val, amount);
    mulk_sqlite_unlock();
    return rc;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_exec(int64_t handle, const char* sql) {
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db || !sql) { mulk_sqlite_unlock(); return -1; }
    if (mulk_sq_strncasecmp(sql, "CREATE ", 7) == 0 || mulk_sq_strncasecmp(sql, "BEGIN", 5) == 0 ||
        mulk_sq_strncasecmp(sql, "COMMIT", 6) == 0 || mulk_sq_strncasecmp(sql, "ROLLBACK", 8) == 0 ||
        mulk_sq_strncasecmp(sql, "PRAGMA", 6) == 0) {
        int64_t rc = mulk_sq3_exec(db->sq3, sql) >= 0 ? 1 : -1;
        mulk_sqlite_unlock();
        return rc;
    }
    if (mulk_sq_strncasecmp(sql, "INSERT INTO ", 12) == 0) {
        char tbl[64] = "default";
        const char* p = sql + 12;
        while (*p == ' ') p++;
        size_t i = 0;
        while (*p && *p != ' ' && *p != '(' && i + 1 < sizeof(tbl)) tbl[i++] = *p++;
        tbl[i] = '\0';
        const char* vp = mulk_sq_strcasestr(sql, "VALUES");
        char key[128] = "row", val[256] = "";
        int64_t amt = 0;
        if (vp) {
            const char* q1 = strchr(vp, '\'');
            const char* q2 = q1 ? strchr(q1 + 1, '\'') : NULL;
            if (q1 && q2) {
                size_t kl = (size_t)(q2 - q1 - 1);
                if (kl >= sizeof(key)) kl = sizeof(key) - 1;
                memcpy(key, q1 + 1, kl);
                key[kl] = '\0';
                const char* q3 = strchr(q2 + 1, '\'');
                const char* q4 = q3 ? strchr(q3 + 1, '\'') : NULL;
                if (q3 && q4) {
                    size_t vl = (size_t)(q4 - q3 - 1);
                    if (vl >= sizeof(val)) vl = sizeof(val) - 1;
                    memcpy(val, q3 + 1, vl);
                    val[vl] = '\0';
                    const char* d = q4 + 1;
                    while (*d && (*d == ',' || *d == ' ')) d++;
                    if (isdigit((unsigned char)*d) || *d == '-') amt = (int64_t)atoll(d);
                }
            }
        }
        int64_t rc = mulk_sqlite_insert_kv_unlocked(handle, tbl, key, val, amt);
        mulk_sqlite_unlock();
        return rc;
    }
    if (mulk_sq_strncasecmp(sql, "SELECT ", 7) == 0) {
        const char* fp = mulk_sq_strcasestr(sql, "FROM ");
        char tbl[64] = "";
        if (fp) {
            fp += 5;
            while (*fp == ' ') fp++;
            size_t ti = 0;
            while (*fp && *fp != ' ' && *fp != ';' && ti + 1 < sizeof(tbl)) tbl[ti++] = *fp++;
            tbl[ti] = '\0';
        }
        const char* wp = mulk_sq_strcasestr(sql, "WHERE ");
        char wkey[128] = "";
        if (wp) mulk_sq_extract_quoted(wp, wkey, sizeof(wkey));
        int64_t st = mulk_sq3_prepare(
            db->sq3,
            "SELECT col_val FROM _mulk_kv WHERE (?1 = '' OR tbl = ?1) AND (?2 = '' OR col_key = ?2);"
        );
        if (st < 0) { mulk_sqlite_unlock(); return 0; }
        mulk_sq3_bind_str(st, 1, tbl);
        mulk_sq3_bind_str(st, 2, wkey);
        int64_t matched = 0;
        if (db->last_query_str) db->last_query_str[0] = '\0';
        while (mulk_sq3_step(st) == 1) {
            mulk_sq3_col_copy_dyn(st, 0, &db->last_query_str, &db->last_query_cap);
            matched++;
        }
        mulk_sq3_finish(st);
        mulk_sqlite_unlock();
        return matched;
    }
    if (mulk_sq_strncasecmp(sql, "UPDATE ", 7) == 0) {
        char tbl[64] = "";
        const char* p = sql + 7;
        while (*p == ' ') p++;
        size_t ti = 0;
        while (*p && *p != ' ' && ti + 1 < sizeof(tbl)) tbl[ti++] = *p++;
        tbl[ti] = '\0';
        const char* sp = mulk_sq_strcasestr(sql, "SET ");
        const char* wp = mulk_sq_strcasestr(sql, "WHERE ");
        char nval[256] = "", wkey[128] = "";
        if (sp) mulk_sq_extract_quoted(sp, nval, sizeof(nval));
        if (wp) mulk_sq_extract_quoted(wp, wkey, sizeof(wkey));
        int64_t st = mulk_sq3_prepare(
            db->sq3,
            "UPDATE _mulk_kv SET col_val = ?1 WHERE (?2 = '' OR tbl = ?2) AND (?3 = '' OR col_key = ?3);"
        );
        if (st < 0) { mulk_sqlite_unlock(); return -1; }
        mulk_sq3_bind_str(st, 1, nval);
        mulk_sq3_bind_str(st, 2, tbl);
        mulk_sq3_bind_str(st, 3, wkey);
        int64_t rc = mulk_sq3_step(st);
        mulk_sq3_finish(st);
        if (rc < 0) { mulk_sqlite_unlock(); return -1; }
        int64_t ch = mulk_sq3_changes(db->sq3);
        mulk_sqlite_unlock();
        return ch;
    }
    if (mulk_sq_strncasecmp(sql, "DELETE ", 7) == 0) {
        const char* fp = mulk_sq_strcasestr(sql, "FROM ");
        char tbl[64] = "";
        if (fp) {
            fp += 5;
            while (*fp == ' ') fp++;
            size_t ti = 0;
            while (*fp && *fp != ' ' && *fp != ';' && ti + 1 < sizeof(tbl)) tbl[ti++] = *fp++;
            tbl[ti] = '\0';
        }
        const char* wp = mulk_sq_strcasestr(sql, "WHERE ");
        char wkey[128] = "";
        if (wp) mulk_sq_extract_quoted(wp, wkey, sizeof(wkey));
        int64_t st = mulk_sq3_prepare(
            db->sq3,
            "DELETE FROM _mulk_kv WHERE (?1 = '' OR tbl = ?1) AND (?2 = '' OR col_key = ?2);"
        );
        if (st < 0) { mulk_sqlite_unlock(); return -1; }
        mulk_sq3_bind_str(st, 1, tbl);
        mulk_sq3_bind_str(st, 2, wkey);
        int64_t rc = mulk_sq3_step(st);
        mulk_sq3_finish(st);
        if (rc < 0) { mulk_sqlite_unlock(); return -1; }
        int64_t ch = mulk_sq3_changes(db->sq3);
        mulk_sqlite_unlock();
        return ch;
    }
    int64_t rc = mulk_sq3_exec(db->sq3, sql);
    mulk_sqlite_unlock();
    return rc;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_update_versioned(
    int64_t handle, const char* table, const char* key, int64_t expected_rev, const char* new_val
) {
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db || !table || !key) { mulk_sqlite_unlock(); return -1; }
    int64_t st = mulk_sq3_prepare(
        db->sq3,
        "SELECT amount FROM _mulk_kv WHERE tbl = ?1 AND col_key = ?2 LIMIT 1;"
    );
    if (st < 0) { mulk_sqlite_unlock(); return -1; }
    mulk_sq3_bind_str(st, 1, table);
    mulk_sq3_bind_str(st, 2, key);
    if (mulk_sq3_step(st) != 1) {
        mulk_sq3_finish(st);
        mulk_sqlite_unlock();
        return -1;
    }
    int64_t cur = mulk_sq3_col_i64(st, 0);
    mulk_sq3_finish(st);
    if (cur != expected_rev) { mulk_sqlite_unlock(); return -2; }
    int64_t ust = mulk_sq3_prepare(
        db->sq3,
        "UPDATE _mulk_kv SET amount = ?1, col_val = ?2 WHERE tbl = ?3 AND col_key = ?4 AND amount = ?5;"
    );
    if (ust < 0) { mulk_sqlite_unlock(); return -1; }
    mulk_sq3_bind_i64(ust, 1, expected_rev + 1);
    mulk_sq3_bind_str(ust, 2, new_val ? new_val : "");
    mulk_sq3_bind_str(ust, 3, table);
    mulk_sq3_bind_str(ust, 4, key);
    mulk_sq3_bind_i64(ust, 5, expected_rev);
    int64_t urc = mulk_sq3_step(ust);
    mulk_sq3_finish(ust);
    if (urc < 0) { mulk_sqlite_unlock(); return -1; }
    int64_t res = mulk_sq3_changes(db->sq3) > 0 ? (expected_rev + 1) : -2;
    mulk_sqlite_unlock();
    return res;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_count_table(int64_t handle, const char* table) {
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) { mulk_sqlite_unlock(); return -1; }
    int64_t st;
    if (table && table[0]) {
        if (db->st_count_tbl < 0) {
            db->st_count_tbl = mulk_sq3_prepare_persistent(
                db->sq3,
                "SELECT COUNT(*) FROM _mulk_kv WHERE tbl = ?1;"
            );
            if (db->st_count_tbl < 0) { mulk_sqlite_unlock(); return -1; }
        }
        st = db->st_count_tbl;
        mulk_sq3_bind_str_static(st, 1, table);
    } else {
        if (db->st_count < 0) {
            db->st_count = mulk_sq3_prepare_persistent(
                db->sq3,
                "SELECT COUNT(*) FROM _mulk_kv;"
            );
            if (db->st_count < 0) { mulk_sqlite_unlock(); return -1; }
        }
        st = db->st_count;
    }
    int64_t cnt = (mulk_sq3_step(st) == 1) ? mulk_sq3_col_i64(st, 0) : 0;
    (void)mulk_sq3_reset(st);
    mulk_sqlite_unlock();
    return cnt;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_sum_table(int64_t handle, const char* table) {
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) { mulk_sqlite_unlock(); return 0; }
    if (db->st_sum < 0) {
        db->st_sum = mulk_sq3_prepare_persistent(
            db->sq3,
            "SELECT COALESCE(SUM(amount), 0) FROM _mulk_kv WHERE (?1 = '' OR tbl = ?1);"
        );
        if (db->st_sum < 0) { mulk_sqlite_unlock(); return 0; }
    }
    int64_t st = db->st_sum;
    mulk_sq3_bind_str_static(st, 1, table ? table : "");
    int64_t sum = (mulk_sq3_step(st) == 1) ? mulk_sq3_col_i64(st, 0) : 0;
    (void)mulk_sq3_reset(st);
    mulk_sqlite_unlock();
    return sum;
}

MULK_SQ_UNUSED static inline const char* mulk_sqlite_find_val(int64_t handle, const char* table, const char* key) {
    if (!key) return "";
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) { mulk_sqlite_unlock(); return ""; }
    int64_t st;
    const char* tbl_arg = NULL;
    if (table && table[0]) {
        if (db->st_find_tbl < 0) {
            db->st_find_tbl = mulk_sq3_prepare_persistent(
                db->sq3,
                "SELECT col_val FROM _mulk_kv WHERE tbl = ?1 AND col_key = ?2 ORDER BY rowid DESC LIMIT 1;"
            );
            if (db->st_find_tbl < 0) { mulk_sqlite_unlock(); return ""; }
        }
        st = db->st_find_tbl;
        tbl_arg = table;
    } else {
        if (db->st_find < 0) {
            db->st_find = mulk_sq3_prepare_persistent(
                db->sq3,
                "SELECT col_val FROM _mulk_kv WHERE col_key = ?1 ORDER BY rowid DESC LIMIT 1;"
            );
            if (db->st_find < 0) { mulk_sqlite_unlock(); return ""; }
        }
        st = db->st_find;
    }
    mulk_sq3_exec_kv_find_dyn(st, tbl_arg, key, &db->last_query_str, &db->last_query_cap);
    const char* out = mulk_sq_copy_to_tls(db->last_query_str);
    mulk_sqlite_unlock();
    return out;
}

MULK_SQ_UNUSED static inline const char* mulk_sqlite_last_str(int64_t handle) {
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    const char* out = (db && db->last_query_str) ? mulk_sq_copy_to_tls(db->last_query_str) : "";
    mulk_sqlite_unlock();
    return out;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_prepare(int64_t handle, const char* sql) {
    if (!sql) return -1;
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) { mulk_sqlite_unlock(); return -1; }
    int64_t st = mulk_sq3_prepare(db->sq3, sql);
    mulk_sqlite_unlock();
    return st;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_bind_str(int64_t st, int64_t pos1, const char* val) {
    return mulk_sq3_bind_str(st, pos1, val);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_bind_i64(int64_t st, int64_t pos1, int64_t val) {
    return mulk_sq3_bind_i64(st, pos1, val);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_bind_f64(int64_t st, int64_t pos1, double val) {
    return mulk_sq3_bind_f64(st, pos1, val);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_bind_null(int64_t st, int64_t pos1) {
    return mulk_sq3_bind_null(st, pos1);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_step(int64_t st) {
    return mulk_sq3_step(st);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_col_count(int64_t st) {
    return mulk_sq3_col_count(st);
}

MULK_SQ_UNUSED static inline const char* mulk_sqlite_col_name(int64_t st, int64_t col0) {
    return mulk_sq3_col_name(st, col0);
}

MULK_SQ_UNUSED static inline bool mulk_sqlite_col_is_null(int64_t st, int64_t col0) {
    return mulk_sq3_col_is_null(st, col0) != 0;
}

MULK_SQ_UNUSED static inline const char* mulk_sqlite_col_str(int64_t st, int64_t col0) {
    return mulk_sq3_col_str_dyn(st, col0);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_col_i64(int64_t st, int64_t col0) {
    return mulk_sq3_col_i64(st, col0);
}

MULK_SQ_UNUSED static inline double mulk_sqlite_col_f64(int64_t st, int64_t col0) {
    return mulk_sq3_col_f64(st, col0);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_reset(int64_t st) {
    int64_t rc = mulk_sq3_reset(st);
    (void)mulk_sq3_clear_bindings(st);
    return rc;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_finalize(int64_t st) {
    return mulk_sq3_finish(st);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_changes(int64_t handle) {
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    int64_t ch = db ? mulk_sq3_changes(db->sq3) : 0;
    mulk_sqlite_unlock();
    return ch;
}

MULK_SQ_UNUSED static inline const char* mulk_sqlite_last_error(void) {
    return mulk_sq3_last_error();
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_close(int64_t handle) {
    mulk_sqlite_lock();
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) { mulk_sqlite_unlock(); return 0; }
    if (db->st_insert >= 0) { mulk_sq3_finish(db->st_insert); db->st_insert = -1; }
    if (db->st_count >= 0) { mulk_sq3_finish(db->st_count); db->st_count = -1; }
    if (db->st_count_tbl >= 0) { mulk_sq3_finish(db->st_count_tbl); db->st_count_tbl = -1; }
    if (db->st_find >= 0) { mulk_sq3_finish(db->st_find); db->st_find = -1; }
    if (db->st_find_tbl >= 0) { mulk_sq3_finish(db->st_find_tbl); db->st_find_tbl = -1; }
    if (db->st_sum >= 0) { mulk_sq3_finish(db->st_sum); db->st_sum = -1; }
    if (db->sq3 >= 0) mulk_sq3_close(db->sq3);
    free(db->last_query_str);
    db->last_query_str = NULL;
    db->last_query_cap = 0;
    db->open = false;
    db->sq3 = -1;
    mulk_sqlite_unlock();
    return 1;
}

#endif // MULK_SQLITE_RT_H
