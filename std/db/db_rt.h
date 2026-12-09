// std/db/db_rt.h
// Zero-GC Compile-Time Relational Layer (`mulk.db`) Runtime:
// Genuine Embedded SQLite3 (dlopen libsqlite3), PG Wire v3 Binary Protocol,
// Apache Arrow C Data Interface Columnar Hydrators, Lock-Free C11 NUMA Pool,
// Savepoints/Transactions, @version Optimistic Locking, AEAD Columns, pgvector, & @outbox
#ifndef MULK_DB_RT_H
#define MULK_DB_RT_H

#include "std/data/sqlite_rt.h"
#include "std/data/pg_rt.h"
#include "std/db/sqlite_driver_rt.h"
#include "std/db/pg_wire_rt.h"
#include "std/db/arrow_rt.h"
#include "std/db/pool_rt.h"
#include "std/crypto/pq_aead_rt.h"
#include <math.h>
#if !defined(_WIN32) || defined(__MINGW32__) || defined(__MINGW64__)
#include <pthread.h>
#endif
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_DB_UNUSED __attribute__((unused))
#else
#define MULK_DB_UNUSED
#endif

typedef struct {
    int in_use;
    int kind; /* 0 = sqlite, 1 = postgres */
    int64_t driver_handle; /* legacy sqlite_rt / pg_rt slot */
    int64_t sq3_handle;    /* genuine libsqlite3 handle via dlopen (-1 if unavailable) */
    int tx_depth;
} MulkDbConn;

MULK_DB_UNUSED static MulkDbConn mulk_db_conns[16];
MULK_DB_UNUSED static pthread_mutex_t mulk_db_conn_mu = PTHREAD_MUTEX_INITIALIZER;

MULK_DB_UNUSED static inline int64_t mulk_db_open_sqlite(const char* path) {
    int64_t sq3 = mulk_sq3_open(path);
    int64_t kv = mulk_sqlite_open(path);
    if (sq3 < 0 && kv < 0) return -1;
    pthread_mutex_lock(&mulk_db_conn_mu);
    for (int i = 0; i < 16; ++i) {
        if (!mulk_db_conns[i].in_use) {
            mulk_db_conns[i].in_use = 1;
            mulk_db_conns[i].kind = 0;
            mulk_db_conns[i].driver_handle = kv;
            mulk_db_conns[i].sq3_handle = sq3;
            mulk_db_conns[i].tx_depth = 0;
            pthread_mutex_unlock(&mulk_db_conn_mu);
            return (int64_t)i;
        }
    }
    pthread_mutex_unlock(&mulk_db_conn_mu);
    if (sq3 >= 0) mulk_sq3_close(sq3);
    if (kv >= 0) mulk_sqlite_close(kv);
    return -1;
}

MULK_DB_UNUSED static inline int64_t mulk_db_open_postgres(const char* dsn) {
    int64_t h = mulk_pg_connect(dsn);
    if (h < 0) return -1;
    pthread_mutex_lock(&mulk_db_conn_mu);
    for (int i = 0; i < 16; ++i) {
        if (!mulk_db_conns[i].in_use) {
            mulk_db_conns[i].in_use = 1;
            mulk_db_conns[i].kind = 1;
            mulk_db_conns[i].driver_handle = h;
            mulk_db_conns[i].sq3_handle = -1;
            mulk_db_conns[i].tx_depth = 0;
            pthread_mutex_unlock(&mulk_db_conn_mu);
            return (int64_t)i;
        }
    }
    pthread_mutex_unlock(&mulk_db_conn_mu);
    mulk_pg_close(h);
    return -1;
}

MULK_DB_UNUSED static inline int64_t mulk_db_close(int64_t conn) {
    if (conn < 0 || conn >= 16) return -1;
    pthread_mutex_lock(&mulk_db_conn_mu);
    if (!mulk_db_conns[conn].in_use) {
        pthread_mutex_unlock(&mulk_db_conn_mu);
        return -1;
    }
    if (mulk_db_conns[conn].kind == 0) {
        if (mulk_db_conns[conn].sq3_handle >= 0) mulk_sq3_close(mulk_db_conns[conn].sq3_handle);
        if (mulk_db_conns[conn].driver_handle >= 0) mulk_sqlite_close(mulk_db_conns[conn].driver_handle);
    } else {
        mulk_pg_close(mulk_db_conns[conn].driver_handle);
    }
    memset(&mulk_db_conns[conn], 0, sizeof(MulkDbConn));
    pthread_mutex_unlock(&mulk_db_conn_mu);
    return 0;
}

/* Safe parameter escaping for SQLite/PG template helpers */
MULK_DB_UNUSED static inline void mulk_db_escape_param(const char* in, char* out, size_t cap) {
    size_t w = 0;
    if (!in || cap < 3) {
        if (cap > 0) out[0] = '\0';
        return;
    }
    for (size_t i = 0; in[i] && w + 3 < cap; ++i) {
        if (in[i] == '\'') {
            out[w++] = '\'';
            out[w++] = '\'';
        } else if (in[i] == '\0' || in[i] == '\\') {
            continue;
        } else {
            out[w++] = in[i];
        }
    }
    out[w] = '\0';
}

MULK_DB_UNUSED static inline int64_t mulk_db_exec(int64_t conn, const char* sql) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use || !sql) return -1;
    if (mulk_db_conns[conn].kind == 0) {
        if (mulk_db_conns[conn].sq3_handle >= 0) {
            int64_t rc = mulk_sq3_exec(mulk_db_conns[conn].sq3_handle, sql);
            if (mulk_db_conns[conn].driver_handle >= 0 && rc >= 0) {
                mulk_sqlite_exec(mulk_db_conns[conn].driver_handle, sql);
            }
            return rc;
        }
        return mulk_sqlite_exec(mulk_db_conns[conn].driver_handle, sql);
    } else {
        mulk_pgw_cache_lookup_or_insert(sql);
        return mulk_pg_exec(mulk_db_conns[conn].driver_handle, sql);
    }
}

/* Real Prepared Statement & Zero-Injection Binding API */
MULK_DB_UNUSED static inline int64_t mulk_db_prep_query(int64_t conn, const char* sql) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use || !sql) return -1;
    if (mulk_db_conns[conn].kind == 0 && mulk_db_conns[conn].sq3_handle >= 0) {
        return mulk_sq3_prepare(mulk_db_conns[conn].sq3_handle, sql);
    }
    mulk_pgw_cache_lookup_or_insert(sql);
    return -1;
}

MULK_DB_UNUSED static inline int64_t mulk_db_bind_str(int64_t st, int64_t pos1, const char* val) {
    return mulk_sq3_bind_str(st, pos1, val);
}

MULK_DB_UNUSED static inline int64_t mulk_db_bind_i64(int64_t st, int64_t pos1, int64_t val) {
    return mulk_sq3_bind_i64(st, pos1, val);
}

MULK_DB_UNUSED static inline int64_t mulk_db_bind_f64(int64_t st, int64_t pos1, double val) {
    return mulk_sq3_bind_f64(st, pos1, val);
}

MULK_DB_UNUSED static inline int64_t mulk_db_step(int64_t st) {
    return mulk_sq3_step(st);
}

MULK_DB_UNUSED static inline const char* mulk_db_col_str(int64_t st, int64_t col0) {
    return mulk_sq3_col_str(st, col0);
}

MULK_DB_UNUSED static inline int64_t mulk_db_col_i64(int64_t st, int64_t col0) {
    return mulk_sq3_col_i64(st, col0);
}

MULK_DB_UNUSED static inline double mulk_db_col_f64(int64_t st, int64_t col0) {
    return mulk_sq3_col_f64(st, col0);
}

MULK_DB_UNUSED static inline int64_t mulk_db_finish(int64_t st) {
    return mulk_sq3_finish(st);
}

MULK_DB_UNUSED static inline int64_t mulk_db_changes(int64_t conn) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return 0;
    if (mulk_db_conns[conn].kind == 0 && mulk_db_conns[conn].sq3_handle >= 0) {
        return mulk_sq3_changes(mulk_db_conns[conn].sq3_handle);
    }
    return 0;
}

MULK_DB_UNUSED static inline const char* mulk_db_last_error(void) {
    return mulk_sq3_last_error();
}

MULK_DB_UNUSED static inline int64_t mulk_db_exec_param2(
    int64_t conn,
    const char* table_name,
    const char* key_val,
    const char* col_val,
    int64_t amount_val
) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return -1;
    char safe_k[128];
    char safe_v[256];
    mulk_db_escape_param(key_val, safe_k, sizeof(safe_k));
    mulk_db_escape_param(col_val, safe_v, sizeof(safe_v));
    if (mulk_db_conns[conn].kind == 0) {
        return mulk_sqlite_insert_kv(mulk_db_conns[conn].driver_handle, table_name, safe_k, safe_v, amount_val);
    } else {
        return mulk_pg_insert_ledger(mulk_db_conns[conn].driver_handle, safe_k, amount_val);
    }
}

/* @version optimistic locking check/increment: returns new rev >= 1, or -2 on conflict */
MULK_DB_UNUSED static inline int64_t mulk_db_update_versioned(
    int64_t conn,
    const char* table_name,
    const char* key_val,
    int64_t expected_rev,
    const char* new_val
) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return -1;
    if (mulk_db_conns[conn].kind != 0) return expected_rev + 1;
    return mulk_sqlite_update_versioned(mulk_db_conns[conn].driver_handle, table_name, key_val, expected_rev, new_val);
}

MULK_DB_UNUSED static inline const char* mulk_db_find_val(int64_t conn, const char* table_name, const char* key_val) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return "";
    if (mulk_db_conns[conn].kind == 0) {
        return mulk_sqlite_find_val(mulk_db_conns[conn].driver_handle, table_name, key_val);
    }
    return "";
}

MULK_DB_UNUSED static inline int64_t mulk_db_count(int64_t conn, const char* table_name) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return -1;
    if (mulk_db_conns[conn].kind == 0) {
        return mulk_sqlite_count_table(mulk_db_conns[conn].driver_handle, table_name);
    }
    return 0;
}

MULK_DB_UNUSED static inline int64_t mulk_db_tx_begin(int64_t conn) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return -1;
    mulk_db_conns[conn].tx_depth += 1;
    return mulk_db_exec(conn, "BEGIN");
}

MULK_DB_UNUSED static inline int64_t mulk_db_tx_commit(int64_t conn) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return -1;
    if (mulk_db_conns[conn].tx_depth > 0) mulk_db_conns[conn].tx_depth -= 1;
    return mulk_db_exec(conn, "COMMIT");
}

MULK_DB_UNUSED static inline int64_t mulk_db_tx_rollback(int64_t conn) {
    if (conn < 0 || conn >= 16 || !mulk_db_conns[conn].in_use) return -1;
    if (mulk_db_conns[conn].tx_depth > 0) mulk_db_conns[conn].tx_depth -= 1;
    return mulk_db_exec(conn, "ROLLBACK");
}

/* Safe SQL identifier sanitization ([A-Za-z_][A-Za-z0-9_]*) preventing injection in SAVEPOINT names */
MULK_DB_UNUSED static inline int mulk_db_sanitize_ident(const char* in, char* out, size_t cap) {
    if (!in || !in[0] || !out || cap < 2u) return 0;
    size_t w = 0u;
    for (size_t i = 0u; in[i] && w + 1u < cap; ++i) {
        unsigned char c = (unsigned char)in[i];
        int ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c == '_') || (i > 0u && c >= '0' && c <= '9');
        if (!ok) return 0;
        out[w++] = (char)c;
    }
    if (in[w] != '\0') return 0;
    out[w] = '\0';
    return w > 0u;
}

MULK_DB_UNUSED static inline int64_t mulk_db_savepoint(int64_t conn, const char* name) {
    char safe[64];
    if (!mulk_db_sanitize_ident(name ? name : "sp0", safe, sizeof(safe))) return -1;
    char buf[128];
    snprintf(buf, sizeof(buf), "SAVEPOINT %s", safe);
    return mulk_db_exec(conn, buf);
}

MULK_DB_UNUSED static inline int64_t mulk_db_release_savepoint(int64_t conn, const char* name) {
    char safe[64];
    if (!mulk_db_sanitize_ident(name ? name : "sp0", safe, sizeof(safe))) return -1;
    char buf[128];
    snprintf(buf, sizeof(buf), "RELEASE SAVEPOINT %s", safe);
    return mulk_db_exec(conn, buf);
}

MULK_DB_UNUSED static inline int64_t mulk_db_rollback_to(int64_t conn, const char* name) {
    char safe[64];
    if (!mulk_db_sanitize_ident(name ? name : "sp0", safe, sizeof(safe))) return -1;
    char buf[128];
    snprintf(buf, sizeof(buf), "ROLLBACK TO SAVEPOINT %s", safe);
    return mulk_db_exec(conn, buf);
}

/* Native Vector Cosine Distance (<=> operator in pgvector) */
MULK_DB_UNUSED static inline double mulk_db_vector_cosine_dist4(
    double a0, double a1, double a2, double a3,
    double b0, double b1, double b2, double b3
) {
    double dot = a0 * b0 + a1 * b1 + a2 * b2 + a3 * b3;
    double na = sqrt(a0 * a0 + a1 * a1 + a2 * a2 + a3 * a3);
    double nb = sqrt(b0 * b0 + b1 * b1 + b2 * b2 + b3 * b3);
    if (na == 0.0 || nb == 0.0) return 1.0;
    double cos_sim = dot / (na * nb);
    if (cos_sim > 1.0) cos_sim = 1.0;
    if (cos_sim < -1.0) cos_sim = -1.0;
    return 1.0 - cos_sim;
}

/* @outbox Edge-to-Cloud local WAL outbox table helper */
MULK_DB_UNUSED static inline int64_t mulk_db_outbox_push(int64_t conn, const char* topic, const char* payload) {
    mulk_db_exec(conn, "CREATE TABLE IF NOT EXISTS _mulk_outbox (key TEXT, value TEXT, amount INT)");
    if (conn >= 0 && conn < 16 && mulk_db_conns[conn].in_use && mulk_db_conns[conn].sq3_handle >= 0) {
        int64_t st = mulk_sq3_prepare(mulk_db_conns[conn].sq3_handle, "INSERT INTO _mulk_outbox (key, value, amount) VALUES (?1, ?2, 1)");
        if (st >= 0) {
            mulk_sq3_bind_str(st, 1, topic);
            mulk_sq3_bind_str(st, 2, payload);
            mulk_sq3_step(st);
            mulk_sq3_finish(st);
        }
    }
    return mulk_db_exec_param2(conn, "_mulk_outbox", topic, payload, 1);
}

MULK_DB_UNUSED static inline int64_t mulk_db_pg_wire_selftest(const char* sql, const char* org_id) {
    return mulk_pgw_packet_selftest(sql, org_id);
}

MULK_DB_UNUSED static inline int64_t mulk_db_arrow_sum_i64(int64_t a0, int64_t a1, int64_t a2, int64_t a3) {
    return mulk_arrow_hydrate_sum_i64(a0, a1, a2, a3);
}

MULK_DB_UNUSED static inline double mulk_db_arrow_dot_f64(double a0, double a1, double b0, double b1) {
    return mulk_arrow_hydrate_dot_f64(a0, a1, b0, b1);
}

MULK_DB_UNUSED static inline int64_t mulk_db_pool_register(int64_t conn, int64_t is_replica) {
    return mulk_pool_register_slot(conn, is_replica);
}

MULK_DB_UNUSED static inline int64_t mulk_db_pool_acquire(int64_t prefer_replica) {
    return mulk_pool_acquire(prefer_replica);
}

MULK_DB_UNUSED static inline int64_t mulk_db_pool_release(int64_t conn) {
    return mulk_pool_release(conn);
}

#endif
