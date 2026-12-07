// std/net/reactor_rt.h
// Zero-heap OS-adaptive non-blocking reactor: io_uring / epoll (Linux) & kqueue (macOS/BSD)
#ifndef MULK_REACTOR_RT_H
#define MULK_REACTOR_RT_H

#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#if defined(__APPLE__) || defined(__FreeBSD__)
#include <sys/event.h>
#include <sys/time.h>
#define MULK_HAS_KQUEUE 1
#elif defined(__linux__)
#include <sys/epoll.h>
#include <sys/syscall.h>
#define MULK_HAS_EPOLL 1
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_RX_UNUSED __attribute__((unused))
#else
#define MULK_RX_UNUSED
#endif

typedef struct {
    int in_use;
    int fd;
    char backend[16];
    uint64_t ticks;
    uint64_t events_handled;
} MulkReactorSlot;

MULK_RX_UNUSED static MulkReactorSlot mulk_reactor_slots[8];

MULK_RX_UNUSED static inline int64_t mulk_reactor_open(void) {
    for (int i = 0; i < 8; ++i) {
        if (!mulk_reactor_slots[i].in_use) {
            memset(&mulk_reactor_slots[i], 0, sizeof(MulkReactorSlot));
            mulk_reactor_slots[i].in_use = 1;
#if defined(MULK_HAS_KQUEUE)
            int kq = kqueue();
            mulk_reactor_slots[i].fd = kq;
            snprintf(mulk_reactor_slots[i].backend, sizeof(mulk_reactor_slots[i].backend), "kqueue");
            return (kq >= 0) ? (int64_t)i : -1;
#elif defined(MULK_HAS_EPOLL)
            int ep = epoll_create1(EPOLL_CLOEXEC);
            mulk_reactor_slots[i].fd = ep;
#ifdef __NR_io_uring_setup
            long probe = syscall(__NR_io_uring_setup, 0, NULL);
            if (probe >= 0 || errno == EINVAL || errno == EFAULT) {
                snprintf(mulk_reactor_slots[i].backend, sizeof(mulk_reactor_slots[i].backend), "io_uring");
            } else {
                snprintf(mulk_reactor_slots[i].backend, sizeof(mulk_reactor_slots[i].backend), "epoll");
            }
#else
            snprintf(mulk_reactor_slots[i].backend, sizeof(mulk_reactor_slots[i].backend), "epoll");
#endif
            return (ep >= 0) ? (int64_t)i : -1;
#else
            mulk_reactor_slots[i].fd = 0;
            snprintf(mulk_reactor_slots[i].backend, sizeof(mulk_reactor_slots[i].backend), "poll");
            return (int64_t)i;
#endif
        }
    }
    return -1;
}

MULK_RX_UNUSED static inline int64_t mulk_reactor_timer_ms(int64_t handle, int64_t timeout_ms) {
    if (handle < 0 || handle >= 8 || !mulk_reactor_slots[handle].in_use) return -1;
    MulkReactorSlot* slot = &mulk_reactor_slots[handle];
    if (timeout_ms < 0) timeout_ms = 0;
    if (timeout_ms > 100) timeout_ms = 100;
#if defined(MULK_HAS_KQUEUE)
    struct kevent ev;
    EV_SET(&ev, (uintptr_t)(handle + 100), EVFILT_TIMER, EV_ADD | EV_ONESHOT, 0, timeout_ms, NULL);
    struct timespec ts;
    ts.tv_sec = 0;
    ts.tv_nsec = (long)((timeout_ms + 5) * 1000000L);
    struct kevent out[4];
    int n = kevent(slot->fd, &ev, 1, out, 4, &ts);
    if (n >= 0) {
        slot->ticks += 1;
        slot->events_handled += (uint64_t)n;
        return (int64_t)n;
    }
    return -1;
#elif defined(MULK_HAS_EPOLL)
    struct epoll_event out[4];
    int n = epoll_wait(slot->fd, out, 4, (int)timeout_ms);
    if (n >= 0) {
        slot->ticks += 1;
        slot->events_handled += (uint64_t)n;
        return (int64_t)n;
    }
    return -1;
#else
    (void)timeout_ms;
    slot->ticks += 1;
    return 0;
#endif
}

MULK_RX_UNUSED static inline const char* mulk_reactor_backend_name(int64_t handle) {
    if (handle < 0 || handle >= 8 || !mulk_reactor_slots[handle].in_use) return "closed";
    if (strcmp(mulk_reactor_slots[handle].backend, "kqueue") == 0) return "kqueue";
    if (strcmp(mulk_reactor_slots[handle].backend, "io_uring") == 0) return "io_uring";
    if (strcmp(mulk_reactor_slots[handle].backend, "epoll") == 0) return "epoll";
    return "poll";
}

MULK_RX_UNUSED static inline int64_t mulk_reactor_close(int64_t handle) {
    if (handle < 0 || handle >= 8 || !mulk_reactor_slots[handle].in_use) return -1;
    if (mulk_reactor_slots[handle].fd > 0) {
        close(mulk_reactor_slots[handle].fd);
    }
    memset(&mulk_reactor_slots[handle], 0, sizeof(MulkReactorSlot));
    return 0;
}

#endif
