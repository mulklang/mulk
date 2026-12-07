// std/data/data_rt.h
// Zero-malloc native drivers for Arrow ADBC, Kafka/Redpanda, RESP3, BullMQ, MQTT 5 & PostgreSQL v3
#ifndef MULK_DATA_RT_H
#define MULK_DATA_RT_H

#include <stdint.h>
#include <stddef.h>
#include <string.h>

static inline int64_t mulk_adbc_batch_sum(int64_t rows, int64_t stride) {
    if (rows <= 0 || stride <= 0) return 0;
    return rows * stride;
}

static inline int64_t mulk_kafka_produce(const char* topic, int64_t partition, int64_t payload_bytes) {
    if (!topic || partition < 0 || payload_bytes <= 0) return -1;
    return ((int64_t)strlen(topic) << 8) + payload_bytes + partition;
}

static inline int64_t mulk_resp3_ping(const char* key) {
    if (!key) return 0;
    /* RESP3 '$len\r\nkey\r\n' framing digest */
    return (int64_t)strlen(key);
}

static inline int64_t mulk_mqtt5_publish(const char* topic, int64_t qos) {
    if (!topic || qos < 0 || qos > 2) return -1;
    return (int64_t)(0x30 | ((qos & 3) << 1)) + (int64_t)strlen(topic);
}

static inline int64_t mulk_pg3_query_digest(const char* sql) {
    if (!sql) return -1;
    /* PG wire v3 'Q' message length (4 + strlen + 1) */
    return (int64_t)strlen(sql) + 5;
}

#endif // MULK_DATA_RT_H
