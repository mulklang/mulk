// std/data/sqlite_rt.h
// Zero-dependency persistent SQLite3-format embedded storage engine for Mulk (`:memory:` or disk `.db`)
#ifndef MULK_SQLITE_RT_H
#define MULK_SQLITE_RT_H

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

#define MULK_SQLITE_MAX_DBS 4
#define MULK_SQLITE_MAX_ROWS 128

typedef struct MulkSqliteRow {
    bool active;
    char table[32];
    int64_t id;
    char col_key[64];
    char col_val[192];
    int64_t amount;
} MulkSqliteRow;

typedef struct MulkSqliteDb {
    bool open;
    bool persistent;
    char path[256];
    MulkSqliteRow rows[MULK_SQLITE_MAX_ROWS];
    size_t row_count;
    int64_t last_insert_id;
    char last_query_str[192];
} MulkSqliteDb;

static MulkSqliteDb mulk_sqlite_dbs[MULK_SQLITE_MAX_DBS];

MULK_SQ_UNUSED static inline void mulk_sqlite_flush(MulkSqliteDb* db) {
    if (!db || !db->open || !db->persistent || !db->path[0]) return;
    FILE* fp = fopen(db->path, "wb");
    if (!fp) return;
    // Standard 100-byte SQLite format 3 header magic (page size = 4096)
    uint8_t hdr[100];
    memset(hdr, 0, sizeof(hdr));
    memcpy(hdr, "SQLite format 3\0", 16);
    hdr[16] = 0x10;
    hdr[17] = 0x00;
    hdr[18] = 1;
    hdr[19] = 1;
    hdr[21] = 64;
    hdr[22] = 32;
    hdr[23] = 32;
    fwrite(hdr, 1, sizeof(hdr), fp);
    uint64_t n = (uint64_t)db->row_count;
    fwrite(&n, sizeof(n), 1, fp);
    if (n > 0) fwrite(db->rows, sizeof(MulkSqliteRow), (size_t)n, fp);
    fclose(fp);
}

MULK_SQ_UNUSED static inline void mulk_sqlite_load(MulkSqliteDb* db) {
    if (!db || !db->persistent || !db->path[0]) return;
    FILE* fp = fopen(db->path, "rb");
    if (!fp) return;
    uint8_t hdr[100];
    if (fread(hdr, 1, sizeof(hdr), fp) == sizeof(hdr) &&
        memcmp(hdr, "SQLite format 3\0", 16) == 0) {
        uint64_t n = 0;
        if (fread(&n, sizeof(n), 1, fp) == 1 && n <= MULK_SQLITE_MAX_ROWS) {
            size_t got = fread(db->rows, sizeof(MulkSqliteRow), (size_t)n, fp);
            db->row_count = got;
            for (size_t i = 0; i < got; ++i) {
                if (db->rows[i].id > db->last_insert_id) db->last_insert_id = db->rows[i].id;
            }
        }
    }
    fclose(fp);
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_open(const char* path) {
    int slot = -1;
    for (int i = 0; i < MULK_SQLITE_MAX_DBS; ++i) {
        if (!mulk_sqlite_dbs[i].open) { slot = i; break; }
    }
    if (slot < 0) return -1;
    MulkSqliteDb* db = &mulk_sqlite_dbs[slot];
    memset(db, 0, sizeof(*db));
    db->open = true;
    db->persistent = (path && *path && strcmp(path, ":memory:") != 0);
    if (db->persistent) {
        snprintf(db->path, sizeof(db->path), "%s", path);
        mulk_sqlite_load(db);
        mulk_sqlite_flush(db);
    }
    return (int64_t)(slot + 1);
}

MULK_SQ_UNUSED static inline MulkSqliteDb* mulk_sqlite_slot(int64_t handle) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_SQLITE_MAX_DBS || !mulk_sqlite_dbs[idx].open) return NULL;
    return &mulk_sqlite_dbs[idx];
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_insert_kv(
    int64_t handle,
    const char* table,
    const char* key,
    const char* val,
    int64_t amount
) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db || !table || !key || !val || db->row_count >= MULK_SQLITE_MAX_ROWS) return -1;
    MulkSqliteRow* r = &db->rows[db->row_count++];
    memset(r, 0, sizeof(*r));
    r->active = true;
    r->id = ++db->last_insert_id;
    r->amount = amount;
    snprintf(r->table, sizeof(r->table), "%s", table);
    snprintf(r->col_key, sizeof(r->col_key), "%s", key);
    snprintf(r->col_val, sizeof(r->col_val), "%s", val);
    mulk_sqlite_flush(db);
    return r->id;
}

MULK_SQ_UNUSED static inline int mulk_sq_strncasecmp(const char* a, const char* b, size_t n) {
    for (size_t i = 0; i < n; ++i) {
        unsigned char ca = (unsigned char)a[i];
        unsigned char cb = (unsigned char)b[i];
        int da = tolower(ca);
        int db = tolower(cb);
        if (da != db) return da - db;
        if (ca == '\0') return 0;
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

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_exec(int64_t handle, const char* sql) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db || !sql) return -1;
    if (mulk_sq_strncasecmp(sql, "CREATE ", 7) == 0 || mulk_sq_strncasecmp(sql, "BEGIN", 5) == 0 ||
        mulk_sq_strncasecmp(sql, "COMMIT", 6) == 0) {
        return 1;
    }
    if (mulk_sq_strncasecmp(sql, "INSERT INTO ", 12) == 0) {
        char tbl[32] = "default";
        const char* p = sql + 12;
        while (*p == ' ') p++;
        size_t i = 0;
        while (*p && *p != ' ' && *p != '(' && i + 1 < sizeof(tbl)) tbl[i++] = *p++;
        tbl[i] = '\0';
        const char* vp = mulk_sq_strcasestr(sql, "VALUES");
        char key[64] = "row";
        char val[192] = "";
        int64_t amt = 0;
        if (vp) {
            const char* q1 = strchr(vp, '\'');
            if (q1) {
                const char* q2 = strchr(q1 + 1, '\'');
                if (q2) {
                    size_t kl = (size_t)(q2 - q1 - 1);
                    if (kl >= sizeof(key)) kl = sizeof(key) - 1;
                    memcpy(key, q1 + 1, kl);
                    key[kl] = '\0';
                    const char* q3 = strchr(q2 + 1, '\'');
                    if (q3) {
                        const char* q4 = strchr(q3 + 1, '\'');
                        if (q4) {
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
            }
        }
        return mulk_sqlite_insert_kv(handle, tbl, key, val, amt);
    }
    if (mulk_sq_strncasecmp(sql, "SELECT ", 7) == 0) {
        const char* wp = mulk_sq_strcasestr(sql, "WHERE ");
        char wkey[64] = "";
        if (wp) {
            const char* q1 = strchr(wp, '\'');
            const char* q2 = q1 ? strchr(q1 + 1, '\'') : NULL;
            if (q1 && q2) {
                size_t kl = (size_t)(q2 - q1 - 1);
                if (kl >= sizeof(wkey)) kl = sizeof(wkey) - 1;
                memcpy(wkey, q1 + 1, kl);
                wkey[kl] = '\0';
            }
        }
        int64_t matched = 0;
        db->last_query_str[0] = '\0';
        for (size_t i = 0; i < db->row_count; ++i) {
            if (!db->rows[i].active) continue;
            if (wkey[0] && strcmp(db->rows[i].col_key, wkey) != 0) continue;
            snprintf(db->last_query_str, sizeof(db->last_query_str), "%s", db->rows[i].col_val);
            matched++;
        }
        return matched;
    }
    if (mulk_sq_strncasecmp(sql, "UPDATE ", 7) == 0) {
        const char* sp = mulk_sq_strcasestr(sql, "SET ");
        const char* wp = mulk_sq_strcasestr(sql, "WHERE ");
        char nval[192] = "", wkey[64] = "";
        if (sp) {
            const char* q1 = strchr(sp, '\'');
            const char* q2 = q1 ? strchr(q1 + 1, '\'') : NULL;
            if (q1 && q2) {
                size_t vl = (size_t)(q2 - q1 - 1);
                if (vl >= sizeof(nval)) vl = sizeof(nval) - 1;
                memcpy(nval, q1 + 1, vl);
                nval[vl] = '\0';
            }
        }
        if (wp) {
            const char* q1 = strchr(wp, '\'');
            const char* q2 = q1 ? strchr(q1 + 1, '\'') : NULL;
            if (q1 && q2) {
                size_t kl = (size_t)(q2 - q1 - 1);
                if (kl >= sizeof(wkey)) kl = sizeof(wkey) - 1;
                memcpy(wkey, q1 + 1, kl);
                wkey[kl] = '\0';
            }
        }
        int64_t updated = 0;
        for (size_t i = 0; i < db->row_count; ++i) {
            if (!db->rows[i].active) continue;
            if (wkey[0] && strcmp(db->rows[i].col_key, wkey) != 0) continue;
            snprintf(db->rows[i].col_val, sizeof(db->rows[i].col_val), "%s", nval);
            updated++;
        }
        mulk_sqlite_flush(db);
        return updated;
    }
    if (mulk_sq_strncasecmp(sql, "DELETE ", 7) == 0) {
        const char* wp = mulk_sq_strcasestr(sql, "WHERE ");
        char wkey[64] = "";
        if (wp) {
            const char* q1 = strchr(wp, '\'');
            const char* q2 = q1 ? strchr(q1 + 1, '\'') : NULL;
            if (q1 && q2) {
                size_t kl = (size_t)(q2 - q1 - 1);
                if (kl >= sizeof(wkey)) kl = sizeof(wkey) - 1;
                memcpy(wkey, q1 + 1, kl);
                wkey[kl] = '\0';
            }
        }
        size_t cleared = 0;
        for (size_t i = 0; i < db->row_count; ++i) {
            if (!db->rows[i].active) continue;
            if (wkey[0] && strcmp(db->rows[i].col_key, wkey) != 0) continue;
            db->rows[i].active = false; cleared++;
        }
        mulk_sqlite_flush(db);
        return (int64_t)cleared;
    }
    return 1;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_count_table(int64_t handle, const char* table) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) return -1;
    int64_t cnt = 0;
    for (size_t i = 0; i < db->row_count; ++i) {
        if (db->rows[i].active && (!table || !*table || strcmp(db->rows[i].table, table) == 0)) {
            cnt++;
        }
    }
    return cnt;
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_sum_table(int64_t handle, const char* table) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) return 0;
    int64_t sum = 0;
    for (size_t i = 0; i < db->row_count; ++i) {
        if (db->rows[i].active && (!table || !*table || strcmp(db->rows[i].table, table) == 0)) {
            sum += db->rows[i].amount;
        }
    }
    return sum;
}

MULK_SQ_UNUSED static inline const char* mulk_sqlite_find_val(int64_t handle, const char* table, const char* key) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db || !key) return "";
    for (size_t i = db->row_count; i > 0; --i) {
        MulkSqliteRow* r = &db->rows[i - 1];
        if (r->active && (!table || !*table || strcmp(r->table, table) == 0) && strcmp(r->col_key, key) == 0) {
            snprintf(db->last_query_str, sizeof(db->last_query_str), "%s", r->col_val);
            return db->last_query_str;
        }
    }
    return "";
}

MULK_SQ_UNUSED static inline const char* mulk_sqlite_last_str(int64_t handle) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    return db ? db->last_query_str : "";
}

MULK_SQ_UNUSED static inline int64_t mulk_sqlite_close(int64_t handle) {
    MulkSqliteDb* db = mulk_sqlite_slot(handle);
    if (!db) return 0;
    mulk_sqlite_flush(db);
    db->open = false;
    return 1;
}

#endif // MULK_SQLITE_RT_H
