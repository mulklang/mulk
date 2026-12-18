#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <sqlite3.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

int main(void) {
    const char* path = "/tmp/mulk_bench_sq3_c.db";
    unlink(path); unlink("/tmp/mulk_bench_sq3_c.db-wal"); unlink("/tmp/mulk_bench_sq3_c.db-shm");
    const char* keys[20] = {"k0","k1","k2","k3","k4","k5","k6","k7","k8","k9","k10","k11","k12","k13","k14","k15","k16","k17","k18","k19"};

    uint64_t t0 = now_ns();
    sqlite3* db = NULL;
    if (sqlite3_open(path, &db) != SQLITE_OK) return 1;
    sqlite3_exec(db, "CREATE TABLE IF NOT EXISTS _mulk_kv (tbl TEXT NOT NULL, col_key TEXT NOT NULL, col_val TEXT NOT NULL, amount INTEGER NOT NULL DEFAULT 0);", NULL, NULL, NULL);
    sqlite3_exec(db, "PRAGMA journal_mode=WAL;", NULL, NULL, NULL);
    sqlite3_exec(db, "PRAGMA synchronous=NORMAL;", NULL, NULL, NULL);
    sqlite3_exec(db, "CREATE INDEX IF NOT EXISTS idx_kv_key ON _mulk_kv(tbl, col_key);", NULL, NULL, NULL);
    sqlite3_exec(db, "BEGIN;", NULL, NULL, NULL);

    sqlite3_stmt* ins = NULL;
    sqlite3_prepare_v2(db, "INSERT INTO _mulk_kv (tbl, col_key, col_val, amount) VALUES (?1, ?2, ?3, ?4);", -1, &ins, NULL);
    for (int64_t i = 0; i < 100000; ++i) {
        sqlite3_reset(ins);
        sqlite3_bind_text(ins, 1, "items", -1, SQLITE_STATIC);
        sqlite3_bind_text(ins, 2, keys[i % 20], -1, SQLITE_STATIC);
        sqlite3_bind_text(ins, 3, "payload_val", -1, SQLITE_STATIC);
        sqlite3_bind_int64(ins, 4, i);
        sqlite3_step(ins);
    }
    sqlite3_finalize(ins);
    sqlite3_exec(db, "COMMIT;", NULL, NULL, NULL);

    sqlite3_stmt* cnt_st = NULL;
    sqlite3_prepare_v2(db, "SELECT COUNT(*) FROM _mulk_kv WHERE tbl = ?1;", -1, &cnt_st, NULL);
    sqlite3_bind_text(cnt_st, 1, "items", -1, SQLITE_STATIC);
    int64_t cnt = (sqlite3_step(cnt_st) == SQLITE_ROW) ? sqlite3_column_int64(cnt_st, 0) : 0;
    sqlite3_finalize(cnt_st);

    sqlite3_stmt* sel = NULL;
    sqlite3_prepare_v2(db, "SELECT col_val FROM _mulk_kv WHERE tbl = ?1 AND col_key = ?2 ORDER BY rowid DESC LIMIT 1;", -1, &sel, NULL);
    int64_t hits = 0;
    for (int64_t q = 0; q < 50000; ++q) {
        sqlite3_reset(sel);
        sqlite3_bind_text(sel, 1, "items", -1, SQLITE_STATIC);
        sqlite3_bind_text(sel, 2, keys[q % 20], -1, SQLITE_STATIC);
        if (sqlite3_step(sel) == SQLITE_ROW) {
            const char* v = (const char*)sqlite3_column_text(sel, 0);
            if (v && strcmp(v, "payload_val") == 0) hits++;
        }
    }
    sqlite3_finalize(sel);
    sqlite3_close(db);
    uint64_t dt = now_ns() - t0;
    unlink(path); unlink("/tmp/mulk_bench_sq3_c.db-wal"); unlink("/tmp/mulk_bench_sq3_c.db-shm");

    int64_t total = cnt + hits;
    double ops = (double)total * 1e9 / (double)(dt ? dt : 1);
    printf("BENCH ns=%llu val=%.1f unit=ops/s sum=%lld\n", (unsigned long long)dt, ops, (long long)total);
    return 0;
}
