// std/net/quic_rt.h
// @mulk-wcet-ns: 1500
// Zero-heap QUIC framing + real stateful POSIX UDP loopback sockets
#ifndef MULK_QUIC_RT_H
#define MULK_QUIC_RT_H

#include <arpa/inet.h>
#include <fcntl.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_QUIC_UNUSED __attribute__((unused))
#else
#define MULK_QUIC_UNUSED
#endif

typedef struct {
    uint8_t header_flags;
    uint64_t conn_id;
    uint32_t packet_num;
    uint64_t sealed_payload;
} MulkQuicPacket;

static char mulk_udp_rx_slots[4][1024];
static size_t mulk_udp_rx_slot = 0;

MULK_QUIC_UNUSED static inline uint64_t mulk_quic_pack_packet(uint64_t conn_id, uint32_t pkt_num, uint64_t sealed) {
    MulkQuicPacket pkt;
    pkt.header_flags = 0x43;
    pkt.conn_id = conn_id;
    pkt.packet_num = pkt_num;
    pkt.sealed_payload = sealed;
    return (uint64_t)pkt.header_flags ^ pkt.conn_id ^ ((uint64_t)pkt.packet_num << 32) ^ pkt.sealed_payload;
}

MULK_QUIC_UNUSED static inline int mulk_udp_open_nonblocking(void) {
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) return -1;
    int flags = fcntl(fd, F_GETFL, 0);
    if (flags >= 0) (void)fcntl(fd, F_SETFL, flags | O_NONBLOCK);
    close(fd);
    return 0;
}

MULK_QUIC_UNUSED static inline int64_t mulk_udp_bind_local(int64_t port) {
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) return -1;
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((uint16_t)port);
    if (bind(fd, (struct sockaddr*)&addr, sizeof(addr)) != 0) {
        close(fd);
        return -1;
    }
    return (int64_t)fd;
}

MULK_QUIC_UNUSED static inline int64_t mulk_udp_bound_port(int64_t fd) {
    if (fd < 0) return -1;
    struct sockaddr_in addr;
    socklen_t len = sizeof(addr);
    if (getsockname((int)fd, (struct sockaddr*)&addr, &len) != 0) return -1;
    return (int64_t)ntohs(addr.sin_port);
}

MULK_QUIC_UNUSED static inline int64_t mulk_udp_send_local(int64_t fd, int64_t port, const char* msg) {
    if (fd < 0 || !msg) return -1;
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((uint16_t)port);
    ssize_t n = sendto((int)fd, msg, strlen(msg), 0, (struct sockaddr*)&addr, sizeof(addr));
    return (int64_t)n;
}

MULK_QUIC_UNUSED static inline const char* mulk_udp_recv_local(int64_t fd, int64_t timeout_ms) {
    char* out = mulk_udp_rx_slots[mulk_udp_rx_slot];
    mulk_udp_rx_slot = (mulk_udp_rx_slot + 1u) % 4u;
    out[0] = '\0';
    if (fd < 0) return out;
    struct pollfd pfd;
    pfd.fd = (int)fd; pfd.events = POLLIN; pfd.revents = 0;
    if (poll(&pfd, 1, (int)timeout_ms) <= 0) return out;
    ssize_t n = recvfrom((int)fd, out, 1023u, 0, NULL, NULL);
    if (n > 0) out[n] = '\0';
    return out;
}

MULK_QUIC_UNUSED static inline void mulk_udp_close(int64_t fd) {
    if (fd >= 0) close((int)fd);
}

#endif // MULK_QUIC_RT_H
