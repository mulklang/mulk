// std/robot/socketcan_rt.h
// Zero-heap Linux SocketCAN + PREEMPT_RT periodic timer ABI with portable host fallback.
#ifndef MULK_SOCKETCAN_RT_H
#define MULK_SOCKETCAN_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#if defined(__linux__)
#include <linux/can.h>
#include <linux/can/raw.h>
#include <net/if.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>
#endif

#if defined(_WIN32)
#include "std/core/win_posix_compat.h"
#endif

static inline void mulk_rt_sleep_ns(uint64_t ns) {
    if (ns == 0) return;
#if defined(_WIN32)
    DWORD ms = (DWORD)(ns / 1000000ULL);
    if (ms == 0) ms = 1;
    Sleep(ms);
#else
    struct timespec req;
    req.tv_sec = (time_t)(ns / 1000000000ULL);
    req.tv_nsec = (long)(ns % 1000000000ULL);
    nanosleep(&req, NULL);
#endif
}

static inline int mulk_socketcan_open(const char* ifname) {
#if defined(__linux__)
    int s = socket(PF_CAN, SOCK_RAW, CAN_RAW);
    if (s < 0) return -1;
    struct ifreq ifr;
    memset(&ifr, 0, sizeof(ifr));
    snprintf(ifr.ifr_name, sizeof(ifr.ifr_name), "%s", ifname);
    if (ioctl(s, SIOCGIFINDEX, &ifr) < 0) {
        close(s);
        return -1;
    }
    struct sockaddr_can addr = {0};
    addr.can_family = AF_CAN;
    addr.can_ifindex = ifr.ifr_ifindex;
    if (bind(s, (struct sockaddr*)&addr, sizeof(addr)) < 0) {
        close(s);
        return -1;
    }
    return s;
#else
    (void)ifname;
    return 0; /* Host simulation handle */
#endif
}

#endif // MULK_SOCKETCAN_RT_H
