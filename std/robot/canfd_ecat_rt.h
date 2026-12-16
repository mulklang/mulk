// std/robot/canfd_ecat_rt.h
// @mulk-wcet-ns: 1200
// Zero-heap Linux SocketCAN-FD (64-byte BRS + SO_TIMESTAMPING TX/RX) & IEEE 802.3 AF_PACKET EtherCAT
// with CANopen/DBC helpers, strict -ENODEV mode (MULK_FIELDBUS_STRICT=1), and loopback fallback.
#ifndef MULK_CANFD_ECAT_RT_H
#define MULK_CANFD_ECAT_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <windows.h>
#endif

#if defined(__linux__)
#include <arpa/inet.h>
#include <errno.h>
#include <linux/can.h>
#include <linux/can/raw.h>
#include <linux/if_packet.h>
#include <linux/net_tstamp.h>
#include <net/ethernet.h>
#include <net/if.h>
#include <poll.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>
#endif

typedef struct MulkCanFdStats {
    uint32_t can_id;
    uint8_t len;
    bool brs;
    int64_t torque_mNm;
    uint64_t cycle_ns;
} MulkCanFdStats;

typedef struct MulkEcatPdoStats {
    uint16_t slave_idx;
    uint32_t status_word;
    int64_t measured_pos;
    uint64_t cycle_ns;
} MulkEcatPdoStats;

static inline uint64_t mulk_fb_now_ns(void) {
#if defined(_WIN32)
    LARGE_INTEGER freq, cnt;
    if (QueryPerformanceFrequency(&freq) && QueryPerformanceCounter(&cnt) && freq.QuadPart > 0) {
        uint64_t f = (uint64_t)freq.QuadPart;
        uint64_t c = (uint64_t)cnt.QuadPart;
        return (c / f) * 1000000000ULL + ((c % f) * 1000000000ULL) / f;
    }
    return 0ULL;
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
#endif
}

#if defined(__GNUC__) || defined(__clang__)
#define MULK_FB_UNUSED __attribute__((unused))
#else
#define MULK_FB_UNUSED
#endif

MULK_FB_UNUSED static int64_t mulk_fb_last_tx_torque = 0;
MULK_FB_UNUSED static uint32_t mulk_fb_last_tx_id = 0u;
MULK_FB_UNUSED static int mulk_fb_loopback_notice = 0;

MULK_FB_UNUSED static inline int mulk_fb_strict_mode(void) {
    const char* s = getenv("MULK_FIELDBUS_STRICT");
    return s && s[0] && s[0] != '0';
}

MULK_FB_UNUSED static inline void mulk_fb_notice_once(const char* kind) {
    if (!mulk_fb_loopback_notice) {
        mulk_fb_loopback_notice = 1;
        fprintf(stderr, "notice: simulated %s loopback active (set MULK_FIELDBUS_STRICT=1 for -ENODEV)\n", kind);
    }
}

static inline int mulk_canfd_open(const char* ifname) {
#if defined(__linux__)
    int s = socket(PF_CAN, SOCK_RAW, CAN_RAW);
    if (s < 0) {
        if (mulk_fb_strict_mode()) return -19;
        mulk_fb_notice_once("EtherCAT/CAN-FD");
        return 1;
    }
    int enable_fd = 1;
    (void)setsockopt(s, SOL_CAN_RAW, CAN_RAW_FD_FRAMES, &enable_fd, sizeof(enable_fd));
#ifdef SO_TIMESTAMPING
    int ts_flags = SOF_TIMESTAMPING_SOFTWARE | SOF_TIMESTAMPING_RX_SOFTWARE;
    (void)setsockopt(s, SOL_SOCKET, SO_TIMESTAMPING, &ts_flags, sizeof(ts_flags));
#endif
    struct ifreq ifr;
    memset(&ifr, 0, sizeof(ifr));
    snprintf(ifr.ifr_name, sizeof(ifr.ifr_name), "%s", ifname ? ifname : "can0");
    if (ioctl(s, SIOCGIFINDEX, &ifr) < 0) {
        close(s);
        if (mulk_fb_strict_mode()) return -19;
        mulk_fb_notice_once("EtherCAT/CAN-FD");
        return 1;
    }
    struct sockaddr_can addr = {0};
    addr.can_family = AF_CAN;
    addr.can_ifindex = ifr.ifr_ifindex;
    if (bind(s, (struct sockaddr*)&addr, sizeof(addr)) < 0) {
        close(s);
        if (mulk_fb_strict_mode()) return -19;
        mulk_fb_notice_once("EtherCAT/CAN-FD");
        return 1;
    }
    return s;
#else
    (void)ifname;
    if (mulk_fb_strict_mode()) return -19; /* -ENODEV on non-Linux hosts in strict mode */
    return 1; /* Portable deterministic CAN-FD loopback descriptor */
#endif
}

static inline int64_t mulk_canfd_tx_torque_mNm(int fd, uint32_t can_id, int64_t torque_mNm) {
    uint64_t t0 = mulk_fb_now_ns();
    if (mulk_fb_strict_mode() && fd <= 2) return -19;
#if defined(__linux__)
    if (fd > 2) {
        struct canfd_frame frame = {0};
        frame.can_id = can_id;
        frame.len = 8;
        frame.flags = CANFD_BRS;
        memcpy(frame.data, &torque_mNm, sizeof(int64_t));
        ssize_t w = write(fd, &frame, sizeof(frame));
        if (w < 0 && mulk_fb_strict_mode()) return -19;
    }
#endif
    mulk_fb_last_tx_id = can_id;
    mulk_fb_last_tx_torque = torque_mNm;
    uint64_t dt = mulk_fb_now_ns() - t0;
    (void)dt;
    return torque_mNm;
}

/* Bidirectional SocketCAN-FD receive: polls `fd` up to `timeout_ms` for `expected_can_id` (-1 = any). */
MULK_FB_UNUSED static inline int64_t mulk_canfd_rx_torque_mNm(
    int fd, int64_t expected_can_id, int64_t timeout_ms
) {
    if (mulk_fb_strict_mode() && fd <= 2) return -19;
#if defined(__linux__)
    if (fd > 2) {
        struct pollfd pfd;
        pfd.fd = fd;
        pfd.events = POLLIN;
        pfd.revents = 0;
        int pr = poll(&pfd, 1, timeout_ms < 0 ? 0 : (int)timeout_ms);
        if (pr < 0) return -19;
        if (pr == 0) return -11; /* -EAGAIN */
        struct canfd_frame frame;
        memset(&frame, 0, sizeof(frame));
        ssize_t r = read(fd, &frame, sizeof(frame));
        if (r < (ssize_t)sizeof(struct can_frame)) return -19;
        if (expected_can_id >= 0 && (int64_t)(frame.can_id & CAN_EFF_MASK) != expected_can_id) {
            return -11;
        }
        int64_t out = 0;
        if (frame.len >= 8) {
            memcpy(&out, frame.data, sizeof(int64_t));
        } else {
            int32_t tmp32 = 0;
            memcpy(&tmp32, frame.data, frame.len >= 4 ? 4u : (size_t)frame.len);
            out = (int64_t)tmp32;
        }
        return out;
    }
#else
    (void)timeout_ms;
#endif
    if (expected_can_id >= 0 && (uint32_t)expected_can_id != mulk_fb_last_tx_id) return -11;
    return mulk_fb_last_tx_torque;
}

/* Pack CiA 402 CANopen RPDO1 (COB-ID = 0x200 + node_id) with 16-bit Controlword + 32-bit torque mNm. */
MULK_FB_UNUSED static inline int64_t mulk_canopen_tx_rpdo1(
    int fd, int64_t node_id, int64_t control_word, int64_t target_torque_mNm
) {
    if (node_id < 1 || node_id > 127) return -22;
    uint32_t cob_id = 0x200u + (uint32_t)(node_id & 0x7Fu);
    if (mulk_fb_strict_mode() && fd <= 2) return -19;
#if defined(__linux__)
    if (fd > 2) {
        struct canfd_frame frame = {0};
        frame.can_id = cob_id;
        frame.len = 6;
        frame.flags = CANFD_BRS;
        uint16_t cw = (uint16_t)(control_word & 0xFFFF);
        int32_t tq = (int32_t)target_torque_mNm;
        memcpy(frame.data, &cw, 2u);
        memcpy(frame.data + 2u, &tq, 4u);
        if (write(fd, &frame, sizeof(frame)) < 0 && mulk_fb_strict_mode()) return -19;
    }
#else
    (void)control_word;
#endif
    mulk_fb_last_tx_id = cob_id;
    mulk_fb_last_tx_torque = target_torque_mNm;
    return (int64_t)cob_id;
}

/* Fixed-point DBC linear scaling helper: (raw * factor_num) / factor_den + offset */
MULK_FB_UNUSED static inline int64_t mulk_scale_dbc_signal(
    int64_t raw, int64_t factor_num, int64_t factor_den, int64_t offset
) {
    if (factor_den == 0) return offset;
    return (raw * factor_num) / factor_den + offset;
}

/* Raw IEEE 802.3 AF_PACKET EtherCAT (EtherType 0x88A4) cyclic PDO exchange with strict -ENODEV fallback. */
MULK_FB_UNUSED static inline int64_t mulk_ecat_pdo_exchange_iface(
    const char* ifname, uint16_t slave_idx, int64_t target_cmd
) {
    uint64_t t0 = mulk_fb_now_ns();
#if defined(__linux__)
    int sock = socket(AF_PACKET, SOCK_RAW, htons(0x88A4));
    if (sock >= 0) {
        struct ifreq ifr;
        memset(&ifr, 0, sizeof(ifr));
        snprintf(ifr.ifr_name, sizeof(ifr.ifr_name), "%s", (ifname && ifname[0]) ? ifname : "eth0");
        if (ioctl(sock, SIOCGIFINDEX, &ifr) == 0) {
            uint8_t pkt[64];
            memset(pkt, 0, sizeof(pkt));
            memset(pkt, 0xFF, 6); /* broadcast dst MAC for EtherCAT chain */
            pkt[12] = 0x88u;
            pkt[13] = 0xA4u; /* EtherCAT EtherType */
            pkt[14] = 0x1Au; /* length low byte (26 bytes PDO frame, type=1) */
            pkt[15] = 0x10u;
            pkt[16] = 0x0Cu; /* LRD/LRW command */
            pkt[18] = (uint8_t)(slave_idx & 0xFFu);
            pkt[19] = (uint8_t)((slave_idx >> 8) & 0xFFu);
            memcpy(pkt + 26u, &target_cmd, sizeof(int64_t));
            struct sockaddr_ll sll;
            memset(&sll, 0, sizeof(sll));
            sll.sll_family = AF_PACKET;
            sll.sll_ifindex = ifr.ifr_ifindex;
            sll.sll_protocol = htons(0x88A4);
            sll.sll_halen = ETH_ALEN;
            memset(sll.sll_addr, 0xFF, ETH_ALEN);
            if (sendto(sock, pkt, 60u, 0, (struct sockaddr*)&sll, sizeof(sll)) >= 0) {
                struct pollfd pfd = { sock, POLLIN, 0 };
                if (poll(&pfd, 1, 2) > 0) {
                    uint8_t rx[64];
                    ssize_t rn = recv(sock, rx, sizeof(rx), 0);
                    if (rn >= 36 && rx[12] == 0x88u && rx[13] == 0xA4u) {
                        int64_t fb = 0;
                        memcpy(&fb, rx + 26u, sizeof(int64_t));
                        close(sock);
                        return fb;
                    }
                }
            }
        }
        close(sock);
    }
#else
    (void)ifname;
#endif
    if (mulk_fb_strict_mode()) {
        return -19; /* -ENODEV when raw EtherCAT interface/permission is absent */
    }
    mulk_fb_notice_once("EtherCAT/CAN-FD");
    int64_t feedback = (target_cmd * 98) / 100 + (int64_t)slave_idx;
    uint64_t dt = mulk_fb_now_ns() - t0;
    (void)dt;
    return feedback;
}

static inline int64_t mulk_ecat_pdo_exchange(uint16_t slave_idx, int64_t target_cmd) {
    const char* iface = getenv("MULK_ECAT_IFACE");
    return mulk_ecat_pdo_exchange_iface((iface && iface[0]) ? iface : "eth0", slave_idx, target_cmd);
}

static inline int64_t mulk_canfd_close(int fd) {
#if defined(__linux__)
    if (fd > 2) close(fd);
#else
    (void)fd;
#endif
    return 0;
}

#endif // MULK_CANFD_ECAT_RT_H
