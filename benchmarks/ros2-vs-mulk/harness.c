// benchmarks/ros2-vs-mulk/harness.c
// Compares Mulk-style zero-heap lock-free 2 kHz control ticks vs.
// a dynamic heap-allocating + mutex-locked pub/sub baseline (modeling ROS 2 C++ overhead).
#if !defined(__APPLE__)
#define _POSIX_C_SOURCE 200809L
#endif
#include <math.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

enum { ITERS = 2000 };

static inline uint64_t now_ns(void) {
#if defined(__APPLE__)
    return clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
#endif
}

static int cmp_u64(const void* a, const void* b) {
    uint64_t va = *(const uint64_t*)a;
    uint64_t vb = *(const uint64_t*)b;
    return (va > vb) - (va < vb);
}

static void print_stats(const char* label, uint64_t* samples, size_t n) {
    qsort(samples, n, sizeof(uint64_t), cmp_u64);
    double sum = 0.0;
    for (size_t i = 0; i < n; ++i) sum += (double)samples[i];
    double mean = sum / (double)n;
    double var = 0.0;
    for (size_t i = 0; i < n; ++i) {
        double d = (double)samples[i] - mean;
        var += d * d;
    }
    double stddev = sqrt(var / (double)n);
    uint64_t p50 = samples[n / 2];
    uint64_t p95 = samples[(size_t)((double)n * 0.95)];
    uint64_t p99 = samples[(size_t)((double)n * 0.99)];
    uint64_t maxv = samples[n - 1];
    printf("%-34s | P50: %5llu ns | P95: %5llu ns | P99: %6llu ns | Max: %7llu ns | Jitter(sd): %7.1f ns\n",
           label,
           (unsigned long long)p50,
           (unsigned long long)p95,
           (unsigned long long)p99,
           (unsigned long long)maxv,
           stddev);
}

// Wait-free latest-pose atomic slot + zero-heap SPSC ring (Mulk model)
static _Atomic uint64_t g_latest_pose_bits = 0;
static double g_spsc_ring[256];
static volatile uint64_t g_sink = 0;

static inline double mulk_limit(double v, double lo, double hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

static inline uint64_t mulk_seal(double val, uint64_t key) {
    uint64_t bits = 0;
    memcpy(&bits, &val, sizeof(bits));
    return (bits ^ key) * 0x100000001b3ULL;
}

static void run_mulk_zero_heap(uint64_t* lat_ns) {
    double target = 0.5;
    uint64_t tbits = 0;
    memcpy(&tbits, &target, sizeof(tbits));
    atomic_store_explicit(&g_latest_pose_bits, tbits, memory_order_relaxed);

    for (size_t i = 0; i < ITERS; ++i) {
        uint64_t t0 = now_ns();
        uint64_t raw = atomic_load_explicit(&g_latest_pose_bits, memory_order_relaxed);
        double tgt = 0.0;
        memcpy(&tgt, &raw, sizeof(tgt));
        double measured = 0.15 + 0.0001 * (double)(i & 63);
        double torque = (tgt - measured) * 42.0;
        double safe = mulk_limit(torque, -40.0, 40.0);
        g_spsc_ring[i & 255] = safe;
        g_sink ^= mulk_seal(safe, 0xcbf29ce484222325ULL);
        uint64_t t1 = now_ns();
        lat_ns[i] = t1 - t0;
    }
}

// Heap + Mutex + Serialization baseline (ROS 2 intra-process C++ overhead proxy)
typedef struct {
    double joint_angles[8];
    uint64_t seq;
    char topic[32];
} MsgPacket;

static pthread_mutex_t g_bus_mtx = PTHREAD_MUTEX_INITIALIZER;
static double g_last_torque = 0.0;
static MsgPacket* volatile g_escape_slot = NULL;

__attribute__((noinline)) static MsgPacket* alloc_packet(void) {
    return (MsgPacket*)malloc(sizeof(MsgPacket));
}

__attribute__((noinline)) static void free_packet(MsgPacket* p) {
    free(p);
}

static void run_heap_mutex_baseline(uint64_t* lat_ns) {
    for (size_t i = 0; i < ITERS; ++i) {
        uint64_t t0 = now_ns();
        MsgPacket* in_msg = alloc_packet();
        MsgPacket* out_msg = alloc_packet();
        g_escape_slot = in_msg;
        in_msg->seq = i;
        snprintf(in_msg->topic, sizeof(in_msg->topic), "/joint_states");
        in_msg->joint_angles[0] = 0.15 + 0.0001 * (double)(i & 63);

        pthread_mutex_lock(&g_bus_mtx);
        double torque = (0.5 - in_msg->joint_angles[0]) * 42.0;
        double safe = mulk_limit(torque, -40.0, 40.0);
        out_msg->seq = i;
        snprintf(out_msg->topic, sizeof(out_msg->topic), "/torque_cmd");
        out_msg->joint_angles[0] = safe;
        g_last_torque = out_msg->joint_angles[0];
        g_escape_slot = out_msg;
        pthread_mutex_unlock(&g_bus_mtx);

        free_packet(in_msg);
        free_packet(out_msg);
        uint64_t t1 = now_ns();
        lat_ns[i] = t1 - t0;
    }
    (void)g_escape_slot;
    g_sink ^= (uint64_t)g_last_torque;
}

int main(void) {
    uint64_t mulk_lat[ITERS];
    uint64_t base_lat[ITERS];

    // Warmup
    run_mulk_zero_heap(mulk_lat);
    run_heap_mutex_baseline(base_lat);

    run_mulk_zero_heap(mulk_lat);
    run_heap_mutex_baseline(base_lat);

    printf("2 kHz Control Loop Benchmark (%d iterations, 500 us deadline)\n", ITERS);
    printf("--------------------------------------------------------------------------------------------------------\n");
    print_stats("Mulk Zero-Heap + Wait-Free", mulk_lat, ITERS);
    print_stats("Heap + Mutex Baseline (ROS2 proxy)", base_lat, ITERS);
    return (g_sink == 0xdeadbeefULL) ? 1 : 0;
}
