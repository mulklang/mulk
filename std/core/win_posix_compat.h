// std/core/win_posix_compat.h
// Cross-OS (Windows MinGW/MSVC & POSIX) socket, polling, and dynamic loading shims
#ifndef MULK_WIN_POSIX_COMPAT_H
#define MULK_WIN_POSIX_COMPAT_H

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
#include <stddef.h>
#include <stdint.h>
#include <time.h>

#if defined(_WIN32)
#if !defined(_WIN32_WINNT) || (_WIN32_WINNT < 0x0600)
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>

#if defined(__MINGW32__) || defined(__MINGW64__)
#include <sys/types.h>
#elif !defined(MULK_SSIZE_T_DEFINED)
#define MULK_SSIZE_T_DEFINED 1
typedef intptr_t mulk_ssize_t;
#ifndef ssize_t
#define ssize_t mulk_ssize_t
#endif
#endif

static inline void mulk_win_wsa_startup(void) {
    static int mulk_wsa_inited = 0;
    if (!mulk_wsa_inited) {
        WSADATA wsa;
        (void)WSAStartup(MAKEWORD(2, 2), &wsa);
        mulk_wsa_inited = 1;
    }
}

#ifndef RTLD_LAZY
#define RTLD_LAZY 0
#define RTLD_LOCAL 0
#endif

static inline void* mulk_win_dlopen(const char* path, int flags) {
    (void)flags;
    return path ? (void*)LoadLibraryA(path) : NULL;
}
static inline void* mulk_win_dlsym(void* lib, const char* sym) {
    return (lib && sym) ? (void*)(uintptr_t)GetProcAddress((HMODULE)lib, sym) : NULL;
}
static inline int mulk_win_dlclose(void* lib) {
    return lib ? (FreeLibrary((HMODULE)lib) ? 0 : -1) : -1;
}

#ifndef dlopen
#define dlopen(p, f) mulk_win_dlopen((p), (f))
#define dlsym(h, s) mulk_win_dlsym((h), (s))
#define dlclose(h) mulk_win_dlclose((h))
#endif

#ifndef SHUT_WR
#define SHUT_WR SD_SEND
#endif
#ifndef EINPROGRESS
#define EINPROGRESS WSAEINPROGRESS
#endif
#ifndef EWOULDBLOCK
#define EWOULDBLOCK WSAEWOULDBLOCK
#endif
#ifndef O_NONBLOCK
#define F_GETFL 3
#define F_SETFL 4
#define O_NONBLOCK 0x0800
#endif
#ifndef POLLIN
#define POLLIN POLLRDNORM
#endif
#ifndef POLLOUT
#define POLLOUT POLLWRNORM
#endif

static inline int mulk_win_poll_fd(int fd, short events, int timeout_ms, short* out_revents) {
    mulk_win_wsa_startup();
    WSAPOLLFD pfd;
    pfd.fd = (SOCKET)(uintptr_t)fd;
    pfd.events = events;
    pfd.revents = 0;
    int r = WSAPoll(&pfd, 1, timeout_ms);
    if (out_revents) *out_revents = pfd.revents;
    return r;
}

static inline void mulk_compat_sock_init(void) {
    mulk_win_wsa_startup();
}

static inline int mulk_compat_sock_socket(int af, int type, int proto) {
    mulk_win_wsa_startup();
    SOCKET s = socket(af, type, proto);
    return (s == INVALID_SOCKET) ? -1 : (int)s;
}

static inline void mulk_compat_sock_close(int fd) {
    if (fd >= 0) closesocket((SOCKET)(uintptr_t)fd);
}

static inline ssize_t mulk_compat_sock_send(int fd, const void* buf, size_t len, int flags) {
    return (ssize_t)send((SOCKET)(uintptr_t)fd, (const char*)buf, (int)len, flags);
}

static inline ssize_t mulk_compat_sock_recv(int fd, void* buf, size_t len, int flags) {
    return (ssize_t)recv((SOCKET)(uintptr_t)fd, (char*)buf, (int)len, flags);
}

static inline ssize_t mulk_compat_sock_sendto(
    int fd, const void* buf, size_t len, int flags, const struct sockaddr* dst, socklen_t dlen
) {
    return (ssize_t)sendto((SOCKET)(uintptr_t)fd, (const char*)buf, (int)len, flags, dst, (int)dlen);
}

static inline ssize_t mulk_compat_sock_recvfrom(
    int fd, void* buf, size_t len, int flags, struct sockaddr* src, socklen_t* slen
) {
    return (ssize_t)recvfrom((SOCKET)(uintptr_t)fd, (char*)buf, (int)len, flags, src, slen);
}

static inline int mulk_compat_sock_accept(int fd, struct sockaddr* addr, socklen_t* alen) {
    SOCKET c = accept((SOCKET)(uintptr_t)fd, addr, alen);
    return (c == INVALID_SOCKET) ? -1 : (int)c;
}

static inline int mulk_compat_sock_setsockopt(int fd, int lvl, int opt, const void* val, size_t len) {
    return setsockopt((SOCKET)(uintptr_t)fd, lvl, opt, (const char*)val, (int)len);
}

static inline int mulk_compat_sock_getsockopt(int fd, int lvl, int opt, void* val, socklen_t* len) {
    return getsockopt((SOCKET)(uintptr_t)fd, lvl, opt, (char*)val, len);
}

static inline int mulk_compat_sock_set_nonblock(int fd, int nonblock) {
    u_long mode = nonblock ? 1UL : 0UL;
    return ioctlsocket((SOCKET)(uintptr_t)fd, FIONBIO, &mode);
}

static inline void mulk_compat_sock_set_timeouts_ms(int fd, int rcv_ms, int snd_ms) {
    if (fd < 0) return;
    if (rcv_ms > 0) {
        DWORD rv = (DWORD)rcv_ms;
        (void)mulk_compat_sock_setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &rv, sizeof(rv));
    }
    if (snd_ms > 0) {
        DWORD sv = (DWORD)snd_ms;
        (void)mulk_compat_sock_setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &sv, sizeof(sv));
    }
}

static inline int mulk_compat_sock_poll1(int fd, short events, int timeout_ms, short* out_revents) {
    return mulk_win_poll_fd(fd, events, timeout_ms, out_revents);
}

static inline int mulk_compat_sock_last_eintr(void) {
    return WSAGetLastError() == WSAEINTR;
}

static inline int mulk_compat_sock_last_wouldblock(void) {
    int e = WSAGetLastError();
    return (e == WSAEWOULDBLOCK || e == WSAEINPROGRESS);
}

static inline int mulk_compat_sock_connect_wait(
    int fd, const struct sockaddr* addr, socklen_t alen, int timeout_ms
) {
    (void)mulk_compat_sock_set_nonblock(fd, 1);
    int rc = connect((SOCKET)(uintptr_t)fd, addr, (int)alen);
    if (rc != 0) {
        if (!mulk_compat_sock_last_wouldblock()) return -1;
        if (mulk_compat_sock_poll1(fd, POLLOUT, timeout_ms, NULL) <= 0) return -1;
        int so_err = 0;
        socklen_t slen = sizeof(so_err);
        if (mulk_compat_sock_getsockopt(fd, SOL_SOCKET, SO_ERROR, &so_err, &slen) != 0 || so_err != 0) {
            return -1;
        }
    }
    (void)mulk_compat_sock_set_nonblock(fd, 0);
    return 0;
}

#else // POSIX

#include <arpa/inet.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>

static inline void mulk_compat_sock_init(void) {}

static inline int mulk_compat_sock_socket(int af, int type, int proto) {
    return socket(af, type, proto);
}

static inline void mulk_compat_sock_close(int fd) {
    if (fd >= 0) close(fd);
}

static inline ssize_t mulk_compat_sock_send(int fd, const void* buf, size_t len, int flags) {
    return send(fd, buf, len, flags);
}

static inline ssize_t mulk_compat_sock_recv(int fd, void* buf, size_t len, int flags) {
    return recv(fd, buf, len, flags);
}

static inline ssize_t mulk_compat_sock_sendto(
    int fd, const void* buf, size_t len, int flags, const struct sockaddr* dst, socklen_t dlen
) {
    return sendto(fd, buf, len, flags, dst, dlen);
}

static inline ssize_t mulk_compat_sock_recvfrom(
    int fd, void* buf, size_t len, int flags, struct sockaddr* src, socklen_t* slen
) {
    return recvfrom(fd, buf, len, flags, src, slen);
}

static inline int mulk_compat_sock_accept(int fd, struct sockaddr* addr, socklen_t* alen) {
    return accept(fd, addr, alen);
}

static inline int mulk_compat_sock_setsockopt(int fd, int lvl, int opt, const void* val, size_t len) {
    return setsockopt(fd, lvl, opt, val, (socklen_t)len);
}

static inline int mulk_compat_sock_getsockopt(int fd, int lvl, int opt, void* val, socklen_t* len) {
    return getsockopt(fd, lvl, opt, val, len);
}

static inline int mulk_compat_sock_set_nonblock(int fd, int nonblock) {
    int flags = fcntl(fd, F_GETFL, 0);
    if (flags < 0) return -1;
    int next = nonblock ? (flags | O_NONBLOCK) : (flags & ~O_NONBLOCK);
    return fcntl(fd, F_SETFL, next);
}

static inline void mulk_compat_sock_set_timeouts_ms(int fd, int rcv_ms, int snd_ms) {
    if (fd < 0) return;
    if (rcv_ms > 0) {
        struct timeval rtv;
        rtv.tv_sec = rcv_ms / 1000;
        rtv.tv_usec = (suseconds_t)((rcv_ms % 1000) * 1000);
        (void)setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &rtv, sizeof(rtv));
    }
    if (snd_ms > 0) {
        struct timeval stv;
        stv.tv_sec = snd_ms / 1000;
        stv.tv_usec = (suseconds_t)((snd_ms % 1000) * 1000);
        (void)setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &stv, sizeof(stv));
    }
}

static inline int mulk_compat_sock_poll1(int fd, short events, int timeout_ms, short* out_revents) {
    struct pollfd pfd;
    pfd.fd = fd;
    pfd.events = events;
    pfd.revents = 0;
    int r;
    do {
        r = poll(&pfd, 1, timeout_ms);
    } while (r < 0 && errno == EINTR);
    if (out_revents) *out_revents = pfd.revents;
    return r;
}

static inline int mulk_compat_sock_last_eintr(void) {
    return errno == EINTR;
}

static inline int mulk_compat_sock_last_wouldblock(void) {
    return (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINPROGRESS);
}

static inline int mulk_compat_sock_connect_wait(
    int fd, const struct sockaddr* addr, socklen_t alen, int timeout_ms
) {
    int old_flags = fcntl(fd, F_GETFL, 0);
    if (old_flags >= 0) (void)fcntl(fd, F_SETFL, old_flags | O_NONBLOCK);
    int rc = connect(fd, addr, alen);
    if (rc != 0) {
        if (errno != EINPROGRESS) {
            if (old_flags >= 0) (void)fcntl(fd, F_SETFL, old_flags);
            return -1;
        }
        if (mulk_compat_sock_poll1(fd, POLLOUT, timeout_ms, NULL) <= 0) {
            if (old_flags >= 0) (void)fcntl(fd, F_SETFL, old_flags);
            return -1;
        }
        int so_err = 0;
        socklen_t slen = sizeof(so_err);
        if (getsockopt(fd, SOL_SOCKET, SO_ERROR, &so_err, &slen) != 0 || so_err != 0) {
            if (old_flags >= 0) (void)fcntl(fd, F_SETFL, old_flags);
            return -1;
        }
    }
    if (old_flags >= 0) (void)fcntl(fd, F_SETFL, old_flags);
    return 0;
}

#endif // _WIN32

#endif // MULK_WIN_POSIX_COMPAT_H
