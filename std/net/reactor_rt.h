// std/net/reactor_rt.h
// Zero-heap OS-adaptive non-blocking reactor: io_uring / epoll (Linux), kqueue (macOS/FreeBSD), IOCP (Windows)
#ifndef MULK_REACTOR_RT_H
#define MULK_REACTOR_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _GNU_SOURCE
#define _GNU_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <errno.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#if defined(_WIN32)
#if !defined(_WIN32_WINNT) || (_WIN32_WINNT < 0x0600)
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <windows.h>
#define MULK_HAS_IOCP 1
#else
#include <fcntl.h>
#include <poll.h>
#include <unistd.h>
#if defined(__APPLE__) || defined(__FreeBSD__)
#include <sys/event.h>
#include <sys/time.h>
#define MULK_HAS_KQUEUE 1
#elif defined(__linux__)
#include <sys/epoll.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#define MULK_HAS_EPOLL 1

#if defined(__NR_io_uring_setup) && defined(__NR_io_uring_enter)
#define MULK_HAS_IO_URING_ABI 1
#define MULK_IORING_OFF_SQ_RING   0ULL
#define MULK_IORING_OFF_CQ_RING   0x8000000ULL
#define MULK_IORING_OFF_SQES      0x10000000ULL
#define MULK_IORING_ENTER_GETEVENTS (1U << 0)
#define MULK_IORING_OP_POLL_ADD   6
#define MULK_IORING_OP_TIMEOUT    11

struct mulk_io_sqring_offsets {
    uint32_t head;
    uint32_t tail;
    uint32_t ring_mask;
    uint32_t ring_entries;
    uint32_t flags;
    uint32_t dropped;
    uint32_t array;
    uint32_t resv1;
    uint64_t user_addr;
};

struct mulk_io_cqring_offsets {
    uint32_t head;
    uint32_t tail;
    uint32_t ring_mask;
    uint32_t ring_entries;
    uint32_t overflow;
    uint32_t cqes;
    uint32_t flags;
    uint32_t resv1;
    uint64_t user_addr;
};

struct mulk_io_uring_params {
    uint32_t sq_entries;
    uint32_t cq_entries;
    uint32_t flags;
    uint32_t sq_thread_cpu;
    uint32_t sq_thread_idle;
    uint32_t features;
    uint32_t wq_fd;
    uint32_t resv[3];
    struct mulk_io_sqring_offsets sq_off;
    struct mulk_io_cqring_offsets cq_off;
};

struct mulk_io_uring_sqe {
    uint8_t  opcode;
    uint8_t  flags;
    uint16_t ioprio;
    int32_t  fd;
    union { uint64_t off; uint64_t addr2; };
    union { uint64_t addr; uint64_t splice_off_in; };
    uint32_t len;
    union { uint32_t rw_flags; uint32_t poll32_events; uint32_t timeout_flags; };
    uint64_t user_data;
    uint16_t buf_index;
    uint16_t personality;
    int32_t  splice_fd_in;
    uint64_t __pad2[2];
};

struct mulk_io_uring_cqe {
    uint64_t user_data;
    int32_t  res;
    uint32_t flags;
};

struct mulk_io_timespec {
    int64_t tv_sec;
    int64_t tv_nsec;
};
#endif
#endif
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
    int uses_uring;
    void* win_iocp;
    void* sq_ptr;
    size_t sq_sz;
    void* cq_ptr;
    size_t cq_sz;
    void* sqes_ptr;
    size_t sqes_sz;
    uint32_t sq_head_off;
    uint32_t sq_tail_off;
    uint32_t sq_mask_off;
    uint32_t sq_array_off;
    uint32_t cq_head_off;
    uint32_t cq_tail_off;
    uint32_t cq_mask_off;
    uint32_t cq_cqes_off;
} MulkReactorSlot;

MULK_RX_UNUSED static MulkReactorSlot mulk_reactor_slots[8];

#if defined(MULK_HAS_IO_URING_ABI)
static inline int mulk_reactor_init_uring(MulkReactorSlot* slot) {
    struct mulk_io_uring_params p;
    memset(&p, 0, sizeof(p));
    long rfd = syscall(__NR_io_uring_setup, 16u, &p);
    if (rfd < 0) return -1;

    size_t sq_sz = (size_t)p.sq_off.array + (size_t)p.sq_entries * sizeof(uint32_t);
    size_t cq_sz = (size_t)p.cq_off.cqes + (size_t)p.cq_entries * sizeof(struct mulk_io_uring_cqe);
    size_t sqes_sz = (size_t)p.sq_entries * sizeof(struct mulk_io_uring_sqe);

    void* sq_ptr = mmap(NULL, sq_sz, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_POPULATE, (int)rfd, (off_t)MULK_IORING_OFF_SQ_RING);
    if (sq_ptr == MAP_FAILED) {
        close((int)rfd);
        return -1;
    }
    void* cq_ptr = mmap(NULL, cq_sz, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_POPULATE, (int)rfd, (off_t)MULK_IORING_OFF_CQ_RING);
    if (cq_ptr == MAP_FAILED) {
        munmap(sq_ptr, sq_sz);
        close((int)rfd);
        return -1;
    }
    void* sqes_ptr = mmap(NULL, sqes_sz, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_POPULATE, (int)rfd, (off_t)MULK_IORING_OFF_SQES);
    if (sqes_ptr == MAP_FAILED) {
        munmap(cq_ptr, cq_sz);
        munmap(sq_ptr, sq_sz);
        close((int)rfd);
        return -1;
    }

    slot->fd = (int)rfd;
    slot->uses_uring = 1;
    slot->sq_ptr = sq_ptr;
    slot->sq_sz = sq_sz;
    slot->cq_ptr = cq_ptr;
    slot->cq_sz = cq_sz;
    slot->sqes_ptr = sqes_ptr;
    slot->sqes_sz = sqes_sz;
    slot->sq_head_off = p.sq_off.head;
    slot->sq_tail_off = p.sq_off.tail;
    slot->sq_mask_off = p.sq_off.ring_mask;
    slot->sq_array_off = p.sq_off.array;
    slot->cq_head_off = p.cq_off.head;
    slot->cq_tail_off = p.cq_off.tail;
    slot->cq_mask_off = p.cq_off.ring_mask;
    slot->cq_cqes_off = p.cq_off.cqes;
    snprintf(slot->backend, sizeof(slot->backend), "io_uring");
    return 0;
}

static inline int mulk_reactor_uring_submit_one(
    MulkReactorSlot* slot, uint8_t opcode, int32_t fd, uint64_t addr, uint32_t len, uint32_t flags32, uint64_t user_data
) {
    uint8_t* sq_base = (uint8_t*)slot->sq_ptr;
    uint8_t* cq_base = (uint8_t*)slot->cq_ptr;
    uint32_t* sq_tail = (uint32_t*)(sq_base + slot->sq_tail_off);
    uint32_t sq_mask = *(uint32_t*)(sq_base + slot->sq_mask_off);
    uint32_t* sq_array = (uint32_t*)(sq_base + slot->sq_array_off);
    struct mulk_io_uring_sqe* sqes = (struct mulk_io_uring_sqe*)slot->sqes_ptr;

    uint32_t tail = __atomic_load_n(sq_tail, __ATOMIC_RELAXED);
    uint32_t idx = tail & sq_mask;
    struct mulk_io_uring_sqe* sqe = &sqes[idx];
    memset(sqe, 0, sizeof(*sqe));
    sqe->opcode = opcode;
    sqe->fd = fd;
    sqe->addr = addr;
    sqe->len = len;
    sqe->rw_flags = flags32;
    sqe->user_data = user_data;
    sq_array[idx] = idx;
    __atomic_store_n(sq_tail, tail + 1u, __ATOMIC_RELEASE);

    long submitted = syscall(__NR_io_uring_enter, slot->fd, 1u, 1u, MULK_IORING_ENTER_GETEVENTS, NULL, 0);
    if (submitted < 0 && errno != ETIME && errno != EINTR) return -1;

    uint32_t* cq_head = (uint32_t*)(cq_base + slot->cq_head_off);
    uint32_t* cq_tail = (uint32_t*)(cq_base + slot->cq_tail_off);
    uint32_t head = __atomic_load_n(cq_head, __ATOMIC_RELAXED);
    uint32_t ctail = __atomic_load_n(cq_tail, __ATOMIC_ACQUIRE);
    int n = 0;
    while (head != ctail) {
        head++;
        n++;
    }
    __atomic_store_n(cq_head, head, __ATOMIC_RELEASE);
    slot->ticks += 1;
    slot->events_handled += (uint64_t)n;
    return n;
}
#endif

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
#if defined(MULK_HAS_IO_URING_ABI)
            if (mulk_reactor_init_uring(&mulk_reactor_slots[i]) == 0) {
                return (int64_t)i;
            }
#endif
            int ep = epoll_create1(EPOLL_CLOEXEC);
            mulk_reactor_slots[i].fd = ep;
            snprintf(mulk_reactor_slots[i].backend, sizeof(mulk_reactor_slots[i].backend), "epoll");
            return (ep >= 0) ? (int64_t)i : -1;
#elif defined(MULK_HAS_IOCP)
            HANDLE iocp = CreateIoCompletionPort(INVALID_HANDLE_VALUE, NULL, 0, 0);
            if (!iocp) {
                mulk_reactor_slots[i].in_use = 0;
                return -1;
            }
            mulk_reactor_slots[i].win_iocp = (void*)iocp;
            mulk_reactor_slots[i].fd = 0;
            snprintf(mulk_reactor_slots[i].backend, sizeof(mulk_reactor_slots[i].backend), "iocp");
            return (int64_t)i;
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
#if defined(MULK_HAS_IO_URING_ABI)
    if (slot->uses_uring) {
        struct mulk_io_timespec ts;
        ts.tv_sec = timeout_ms / 1000;
        ts.tv_nsec = (timeout_ms % 1000) * 1000000LL;
        int n = mulk_reactor_uring_submit_one(
            slot, MULK_IORING_OP_TIMEOUT, -1, (uint64_t)(uintptr_t)&ts, 1u, 0u, (uint64_t)(handle + 1)
        );
        return (n >= 0) ? (int64_t)n : -1;
    }
#endif
    struct epoll_event out[4];
    int n = epoll_wait(slot->fd, out, 4, (int)timeout_ms);
    if (n >= 0) {
        slot->ticks += 1;
        slot->events_handled += (uint64_t)n;
        return (int64_t)n;
    }
    return -1;
#elif defined(MULK_HAS_IOCP)
    DWORD bytes = 0;
    ULONG_PTR key = 0;
    LPOVERLAPPED ov = NULL;
    BOOL ok = GetQueuedCompletionStatus((HANDLE)slot->win_iocp, &bytes, &key, &ov, (DWORD)timeout_ms);
    slot->ticks += 1;
    if (ok) {
        slot->events_handled += 1;
        return 1;
    }
    return 0;
#else
    (void)timeout_ms;
    slot->ticks += 1;
    return 0;
#endif
}

MULK_RX_UNUSED static inline int mulk_reactor_wait_fd(int64_t handle, int fd, int timeout_ms) {
    if (fd < 0) return -1;
    if (timeout_ms < 0) timeout_ms = 0;
    if (handle >= 0 && handle < 8 && mulk_reactor_slots[handle].in_use) {
        MulkReactorSlot* slot = &mulk_reactor_slots[handle];
#if defined(MULK_HAS_KQUEUE)
        struct kevent ev;
        EV_SET(&ev, (uintptr_t)fd, EVFILT_READ, EV_ADD | EV_ONESHOT, 0, 0, NULL);
        struct timespec ts;
        ts.tv_sec = timeout_ms / 1000;
        ts.tv_nsec = (long)((timeout_ms % 1000) * 1000000L);
        struct kevent out[2];
        int n = kevent(slot->fd, &ev, 1, out, 2, &ts);
        if (n >= 0) {
            slot->ticks += 1;
            slot->events_handled += (uint64_t)n;
            return n;
        }
#elif defined(MULK_HAS_EPOLL)
#if defined(MULK_HAS_IO_URING_ABI)
        if (slot->uses_uring) {
            struct mulk_io_timespec ts;
            ts.tv_sec = timeout_ms / 1000;
            ts.tv_nsec = (timeout_ms % 1000) * 1000000LL;
            uint8_t* sq_base = (uint8_t*)slot->sq_ptr;
            uint8_t* cq_base = (uint8_t*)slot->cq_ptr;
            uint32_t* sq_tail = (uint32_t*)(sq_base + slot->sq_tail_off);
            uint32_t sq_mask = *(uint32_t*)(sq_base + slot->sq_mask_off);
            uint32_t* sq_array = (uint32_t*)(sq_base + slot->sq_array_off);
            struct mulk_io_uring_sqe* sqes = (struct mulk_io_uring_sqe*)slot->sqes_ptr;
            uint32_t tail = __atomic_load_n(sq_tail, __ATOMIC_RELAXED);

            uint32_t i0 = tail & sq_mask;
            memset(&sqes[i0], 0, sizeof(sqes[i0]));
            sqes[i0].opcode = MULK_IORING_OP_POLL_ADD;
            sqes[i0].flags = (uint8_t)(1u << 2); /* IOSQE_IO_LINK */
            sqes[i0].fd = fd;
            sqes[i0].poll32_events = POLLIN;
            sqes[i0].user_data = 1ULL;
            sq_array[i0] = i0;

            uint32_t i1 = (tail + 1u) & sq_mask;
            memset(&sqes[i1], 0, sizeof(sqes[i1]));
            sqes[i1].opcode = 15u; /* IORING_OP_LINK_TIMEOUT */
            sqes[i1].addr = (uint64_t)(uintptr_t)&ts;
            sqes[i1].len = 1u;
            sqes[i1].user_data = 2ULL;
            sq_array[i1] = i1;

            __atomic_store_n(sq_tail, tail + 2u, __ATOMIC_RELEASE);
            long sub = syscall(__NR_io_uring_enter, slot->fd, 2u, 1u, MULK_IORING_ENTER_GETEVENTS, NULL, 0);
            if (sub >= 0 || errno == ETIME || errno == EINTR) {
                uint32_t* cq_head = (uint32_t*)(cq_base + slot->cq_head_off);
                uint32_t* cq_tail = (uint32_t*)(cq_base + slot->cq_tail_off);
                uint32_t cq_mask = *(uint32_t*)(cq_base + slot->cq_mask_off);
                struct mulk_io_uring_cqe* cqes = (struct mulk_io_uring_cqe*)(cq_base + slot->cq_cqes_off);
                uint32_t head = __atomic_load_n(cq_head, __ATOMIC_RELAXED);
                uint32_t ctail = __atomic_load_n(cq_tail, __ATOMIC_ACQUIRE);
                int ready = 0;
                while (head != ctail) {
                    struct mulk_io_uring_cqe* cqe = &cqes[head & cq_mask];
                    if (cqe->user_data == 1ULL && cqe->res >= 0) ready = 1;
                    head++;
                }
                __atomic_store_n(cq_head, head, __ATOMIC_RELEASE);
                slot->ticks += 1;
                slot->events_handled += (uint64_t)ready;
                return ready;
            }
        }
#endif
        struct epoll_event ev;
        memset(&ev, 0, sizeof(ev));
        ev.events = EPOLLIN;
        ev.data.fd = fd;
        if (epoll_ctl(slot->fd, EPOLL_CTL_ADD, fd, &ev) == 0 || errno == EEXIST) {
            struct epoll_event out[2];
            int n = epoll_wait(slot->fd, out, 2, timeout_ms);
            if (n >= 0) {
                slot->ticks += 1;
                slot->events_handled += (uint64_t)n;
                return n;
            }
        }
#elif defined(MULK_HAS_IOCP)
        WSAPOLLFD pfd;
        pfd.fd = (SOCKET)(uintptr_t)fd;
        pfd.events = POLLRDNORM;
        pfd.revents = 0;
        int n = WSAPoll(&pfd, 1, timeout_ms);
        if (n >= 0) {
            slot->ticks += 1;
            slot->events_handled += (uint64_t)n;
        }
        return n;
#else
        (void)slot;
#endif
    }
#if defined(_WIN32)
    WSAPOLLFD pfd;
    pfd.fd = (SOCKET)(uintptr_t)fd;
    pfd.events = POLLRDNORM;
    pfd.revents = 0;
    return WSAPoll(&pfd, 1, timeout_ms);
#else
    struct pollfd pfd;
    pfd.fd = fd;
    pfd.events = POLLIN;
    pfd.revents = 0;
    return poll(&pfd, 1, timeout_ms);
#endif
}

MULK_RX_UNUSED static inline const char* mulk_reactor_backend_name(int64_t handle) {
    if (handle < 0 || handle >= 8 || !mulk_reactor_slots[handle].in_use) return "closed";
    if (strcmp(mulk_reactor_slots[handle].backend, "kqueue") == 0) return "kqueue";
    if (strcmp(mulk_reactor_slots[handle].backend, "io_uring") == 0) return "io_uring";
    if (strcmp(mulk_reactor_slots[handle].backend, "epoll") == 0) return "epoll";
    if (strcmp(mulk_reactor_slots[handle].backend, "iocp") == 0) return "iocp";
    return "poll";
}

MULK_RX_UNUSED static inline int64_t mulk_reactor_close(int64_t handle) {
    if (handle < 0 || handle >= 8 || !mulk_reactor_slots[handle].in_use) return -1;
    MulkReactorSlot* slot = &mulk_reactor_slots[handle];
#if defined(MULK_HAS_IO_URING_ABI)
    if (slot->uses_uring) {
        if (slot->sqes_ptr && slot->sqes_ptr != MAP_FAILED) munmap(slot->sqes_ptr, slot->sqes_sz);
        if (slot->cq_ptr && slot->cq_ptr != MAP_FAILED) munmap(slot->cq_ptr, slot->cq_sz);
        if (slot->sq_ptr && slot->sq_ptr != MAP_FAILED) munmap(slot->sq_ptr, slot->sq_sz);
    }
#endif
#if defined(MULK_HAS_IOCP)
    if (slot->win_iocp) {
        CloseHandle((HANDLE)slot->win_iocp);
        slot->win_iocp = NULL;
    }
#else
    if (slot->fd > 0) {
        close(slot->fd);
    }
#endif
    memset(slot, 0, sizeof(MulkReactorSlot));
    return 0;
}

#endif
