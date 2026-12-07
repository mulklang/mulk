// std/data/bullmq_rt.h
// Zero-heap BullMQ job queue built on Mulk Redis/Valkey RESP3 (`bull:<queue>:*`)
#ifndef MULK_BULLMQ_RT_H
#define MULK_BULLMQ_RT_H

#include "redis_rt.h"

#if defined(__GNUC__) || defined(__clang__)
#define MULK_BQ_UNUSED __attribute__((unused))
#else
#define MULK_BQ_UNUSED
#endif

#define MULK_BULLMQ_MAX_QUEUES 4
#define MULK_BULLMQ_MAX_JOBS 64

typedef enum MulkBullState {
    BULL_WAIT = 0,
    BULL_ACTIVE = 1,
    BULL_COMPLETED = 2,
    BULL_FAILED = 3
} MulkBullState;

typedef struct MulkBullJob {
    bool used;
    int64_t id;
    int64_t priority;
    int32_t attempts;
    MulkBullState state;
    char name[48];
    char payload[192];
} MulkBullJob;

typedef struct MulkBullQueue {
    bool open;
    int64_t redis_conn;
    int64_t next_id;
    char queue_name[48];
    MulkBullJob jobs[MULK_BULLMQ_MAX_JOBS];
    char last_payload[192];
} MulkBullQueue;

static MulkBullQueue mulk_bull_queues[MULK_BULLMQ_MAX_QUEUES];

MULK_BQ_UNUSED static inline int64_t mulk_bullmq_open(const char* queue_name, int64_t redis_handle) {
    if (!queue_name || !*queue_name) return -1;
    int slot = -1;
    for (int i = 0; i < MULK_BULLMQ_MAX_QUEUES; ++i) {
        if (!mulk_bull_queues[i].open) { slot = i; break; }
    }
    if (slot < 0) return -1;
    MulkBullQueue* q = &mulk_bull_queues[slot];
    memset(q, 0, sizeof(*q));
    q->open = true;
    q->redis_conn = redis_handle;
    snprintf(q->queue_name, sizeof(q->queue_name), "%s", queue_name);
    return (int64_t)(slot + 1);
}

MULK_BQ_UNUSED static inline MulkBullQueue* mulk_bull_slot(int64_t qh) {
    int idx = (int)qh - 1;
    if (idx < 0 || idx >= MULK_BULLMQ_MAX_QUEUES || !mulk_bull_queues[idx].open) return NULL;
    return &mulk_bull_queues[idx];
}

MULK_BQ_UNUSED static inline int64_t mulk_bullmq_enqueue(
    int64_t qh,
    const char* job_name,
    const char* payload_json,
    int64_t priority
) {
    MulkBullQueue* q = mulk_bull_slot(qh);
    if (!q || !job_name || !payload_json) return -1;
    int free_i = -1;
    for (int i = 0; i < MULK_BULLMQ_MAX_JOBS; ++i) {
        if (!q->jobs[i].used) { free_i = i; break; }
    }
    if (free_i < 0) return -1;

    char key_id[96], key_wait[96], key_job[96], id_str[32];
    snprintf(key_id, sizeof(key_id), "bull:%s:id", q->queue_name);
    int64_t jid = (q->redis_conn > 0) ? mulk_redis_incr(q->redis_conn, key_id) : ++q->next_id;
    if (jid <= 0) jid = ++q->next_id;

    MulkBullJob* j = &q->jobs[free_i];
    j->used = true;
    j->id = jid;
    j->priority = priority;
    j->attempts = 0;
    j->state = BULL_WAIT;
    snprintf(j->name, sizeof(j->name), "%s", job_name);
    snprintf(j->payload, sizeof(j->payload), "%s", payload_json);

    if (q->redis_conn > 0) {
        snprintf(key_job, sizeof(key_job), "bull:%s:%lld", q->queue_name, (long long)jid);
        mulk_redis_set(q->redis_conn, key_job, payload_json);
        snprintf(key_wait, sizeof(key_wait), "bull:%s:wait", q->queue_name);
        snprintf(id_str, sizeof(id_str), "%lld", (long long)jid);
        mulk_redis_rpush(q->redis_conn, key_wait, id_str);
    }
    return jid;
}

MULK_BQ_UNUSED static inline int64_t mulk_bullmq_take_next(int64_t qh) {
    MulkBullQueue* q = mulk_bull_slot(qh);
    if (!q) return 0;
    int best = -1;
    for (int i = 0; i < MULK_BULLMQ_MAX_JOBS; ++i) {
        if (!q->jobs[i].used || q->jobs[i].state != BULL_WAIT) continue;
        if (best < 0 || q->jobs[i].priority < q->jobs[best].priority ||
            (q->jobs[i].priority == q->jobs[best].priority && q->jobs[i].id < q->jobs[best].id)) {
            best = i;
        }
    }
    if (best < 0) {
        q->last_payload[0] = '\0';
        return 0;
    }
    q->jobs[best].state = BULL_ACTIVE;
    q->jobs[best].attempts++;
    snprintf(q->last_payload, sizeof(q->last_payload), "%s", q->jobs[best].payload);

    if (q->redis_conn > 0) {
        char key_wait[96], key_act[96], id_str[32];
        snprintf(key_wait, sizeof(key_wait), "bull:%s:wait", q->queue_name);
        mulk_redis_lpop_str(q->redis_conn, key_wait);
        snprintf(key_act, sizeof(key_act), "bull:%s:active", q->queue_name);
        snprintf(id_str, sizeof(id_str), "%lld", (long long)q->jobs[best].id);
        mulk_redis_rpush(q->redis_conn, key_act, id_str);
    }
    return q->jobs[best].id;
}

MULK_BQ_UNUSED static inline const char* mulk_bullmq_active_payload(int64_t qh) {
    MulkBullQueue* q = mulk_bull_slot(qh);
    return q ? q->last_payload : "";
}

MULK_BQ_UNUSED static inline int64_t mulk_bullmq_complete(int64_t qh, int64_t job_id) {
    MulkBullQueue* q = mulk_bull_slot(qh);
    if (!q) return -1;
    for (int i = 0; i < MULK_BULLMQ_MAX_JOBS; ++i) {
        if (q->jobs[i].used && q->jobs[i].id == job_id) {
            q->jobs[i].state = BULL_COMPLETED;
            if (q->redis_conn > 0) {
                char key_done[96], id_str[32];
                snprintf(key_done, sizeof(key_done), "bull:%s:completed", q->queue_name);
                snprintf(id_str, sizeof(id_str), "%lld", (long long)job_id);
                mulk_redis_rpush(q->redis_conn, key_done, id_str);
            }
            return 1;
        }
    }
    return 0;
}

MULK_BQ_UNUSED static inline int64_t mulk_bullmq_fail(int64_t qh, int64_t job_id, int64_t max_attempts) {
    MulkBullQueue* q = mulk_bull_slot(qh);
    if (!q) return -1;
    for (int i = 0; i < MULK_BULLMQ_MAX_JOBS; ++i) {
        if (q->jobs[i].used && q->jobs[i].id == job_id) {
            if ((int64_t)q->jobs[i].attempts < max_attempts) {
                q->jobs[i].state = BULL_WAIT; // automatic retry
                return 0;
            }
            q->jobs[i].state = BULL_FAILED;
            if (q->redis_conn > 0) {
                char key_fail[96], id_str[32];
                snprintf(key_fail, sizeof(key_fail), "bull:%s:failed", q->queue_name);
                snprintf(id_str, sizeof(id_str), "%lld", (long long)job_id);
                mulk_redis_rpush(q->redis_conn, key_fail, id_str);
            }
            return 1;
        }
    }
    return -1;
}

MULK_BQ_UNUSED static inline int64_t mulk_bullmq_count_state(int64_t qh, int64_t state) {
    MulkBullQueue* q = mulk_bull_slot(qh);
    if (!q) return -1;
    int64_t cnt = 0;
    for (int i = 0; i < MULK_BULLMQ_MAX_JOBS; ++i) {
        if (q->jobs[i].used && (int64_t)q->jobs[i].state == state) cnt++;
    }
    return cnt;
}

#endif // MULK_BULLMQ_RT_H
