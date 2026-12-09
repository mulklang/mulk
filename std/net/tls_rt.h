// std/net/tls_rt.h
// Native TLS 1.3 Transport via POSIX dlopen("libssl") (OpenSSL 3.x / 4.x, zero hard -lssl dependency)
#ifndef MULK_TLS_RT_H
#define MULK_TLS_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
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
#if defined(__MINGW32__) || defined(__MINGW64__)
#include <sys/types.h>
#include <pthread.h>
#elif !defined(MULK_SSIZE_T_DEFINED)
#define MULK_SSIZE_T_DEFINED 1
typedef intptr_t mulk_ssize_t;
#ifndef ssize_t
#define ssize_t mulk_ssize_t
#endif
#endif
#else
#include <dlfcn.h>
#include <poll.h>
#include <pthread.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_TLS_UNUSED __attribute__((unused))
#else
#define MULK_TLS_UNUSED
#endif

#define MULK_TLS_VERSION_1_3 0x0304L
#define MULK_SSL_CTRL_SET_TLSEXT_HOSTNAME 55
#define MULK_SSL_CTRL_SET_MIN_PROTO_VERSION 123
#define MULK_TLSEXT_NAMETYPE_host_name 0L
#define MULK_SSL_FILETYPE_PEM 1
#define MULK_SSL_VERIFY_NONE 0
#define MULK_SSL_VERIFY_PEER 1
#define MULK_SSL_ERROR_WANT_READ 2
#define MULK_SSL_ERROR_WANT_WRITE 3
#define MULK_SSL_TLSEXT_ERR_OK 0
#define MULK_SSL_TLSEXT_ERR_NOACK 3

typedef int (*mulk_alpn_select_cb_t)(
    void* ssl, const unsigned char** out, unsigned char* outlen,
    const unsigned char* in, unsigned int inlen, void* arg
);

typedef struct {
    int attempted;
    int ready;
    void* lib;
    int (*init_ssl)(uint64_t, const void*);
    const void* (*tls_server_method)(void);
    const void* (*tls_client_method)(void);
    void* (*ctx_new)(const void*);
    void (*ctx_free)(void*);
    long (*ctx_ctrl)(void*, int, long, void*);
    int (*ctx_use_cert_chain)(void*, const char*);
    int (*ctx_use_cert_file)(void*, const char*, int);
    int (*ctx_use_key_file)(void*, const char*, int);
    int (*ctx_check_key)(const void*);
    int (*ctx_set_def_verify)(void*);
    int (*ctx_load_verify)(void*, const char*, const char*);
    void (*ctx_set_verify)(void*, int, void*);
    int (*ctx_set_alpn_protos)(void*, const unsigned char*, unsigned int);
    void (*ctx_set_alpn_select_cb)(void*, mulk_alpn_select_cb_t, void*);
    void* (*ssl_new)(void*);
    void (*ssl_free)(void*);
    int (*ssl_set_fd)(void*, int);
    long (*ssl_ctrl)(void*, int, long, void*);
    int (*ssl_accept)(void*);
    int (*ssl_connect)(void*);
    int (*ssl_read)(void*, void*, int);
    int (*ssl_write)(void*, const void*, int);
    int (*ssl_pending)(const void*);
    int (*ssl_shutdown)(void*);
    int (*ssl_get_error)(const void*, int);
    const char* (*ssl_get_version)(const void*);
    long (*ssl_get_verify_result)(const void*);
    void (*ssl_get0_alpn)(const void*, const unsigned char**, unsigned int*);
} MulkTlsApi;

MULK_TLS_UNUSED static MulkTlsApi mulk_tls_api;
MULK_TLS_UNUSED static pthread_once_t mulk_tls_once = PTHREAD_ONCE_INIT;

static void mulk_tls_load_once(void) {
    static const char* LIBSSL_CANDS[] = {
        "/opt/homebrew/opt/openssl/lib/libssl.dylib",
        "/opt/homebrew/opt/openssl@3/lib/libssl.3.dylib",
        "/opt/homebrew/lib/libssl.dylib",
        "/usr/local/opt/openssl/lib/libssl.dylib",
        "/usr/local/opt/openssl@3/lib/libssl.3.dylib",
        "/usr/lib/libssl.48.dylib",
        "/usr/lib/libssl.46.dylib",
        "/usr/local/lib/libssl.so",
        "libssl.so.3",
        "libssl.so",
        "libssl.4.dylib",
        "libssl.3.dylib",
        "libssl.dylib",
        "libssl-3-x64.dll",
        "libssl-3-arm64.dll",
        "libssl-3.dll",
        "libssl-1_1-x64.dll",
        "C:\\Program Files\\OpenSSL-Win64\\bin\\libssl-3-x64.dll",
        "C:\\Program Files\\Git\\mingw64\\bin\\libssl-3-x64.dll"
    };
    memset(&mulk_tls_api, 0, sizeof(mulk_tls_api));
    mulk_tls_api.attempted = 1;
    void* lib = NULL;
#if defined(_WIN32)
    for (size_t i = 0; i < sizeof(LIBSSL_CANDS) / sizeof(LIBSSL_CANDS[0]); ++i) {
        lib = (void*)LoadLibraryA(LIBSSL_CANDS[i]);
        if (lib) break;
    }
    #define MULK_TLS_SYM(fn_t, libp, name) ((fn_t)(void*)(uintptr_t)GetProcAddress((HMODULE)(libp), (name)))
    #define MULK_TLS_CLOSE(libp) FreeLibrary((HMODULE)(libp))
#else
    for (size_t i = 0; i < sizeof(LIBSSL_CANDS) / sizeof(LIBSSL_CANDS[0]); ++i) {
        lib = dlopen(LIBSSL_CANDS[i], RTLD_LAZY | RTLD_LOCAL);
        if (lib) break;
    }
    #define MULK_TLS_SYM(fn_t, libp, name) ((fn_t)dlsym((libp), (name)))
    #define MULK_TLS_CLOSE(libp) dlclose((libp))
#endif
    if (!lib) return;

    mulk_tls_api.lib = lib;
    mulk_tls_api.init_ssl = MULK_TLS_SYM(int (*)(uint64_t, const void*), lib, "OPENSSL_init_ssl");
    mulk_tls_api.tls_server_method = MULK_TLS_SYM(const void* (*)(void), lib, "TLS_server_method");
    mulk_tls_api.tls_client_method = MULK_TLS_SYM(const void* (*)(void), lib, "TLS_client_method");
    mulk_tls_api.ctx_new = MULK_TLS_SYM(void* (*)(const void*), lib, "SSL_CTX_new");
    mulk_tls_api.ctx_free = MULK_TLS_SYM(void (*)(void*), lib, "SSL_CTX_free");
    mulk_tls_api.ctx_ctrl = MULK_TLS_SYM(long (*)(void*, int, long, void*), lib, "SSL_CTX_ctrl");
    mulk_tls_api.ctx_use_cert_chain = MULK_TLS_SYM(int (*)(void*, const char*), lib, "SSL_CTX_use_certificate_chain_file");
    mulk_tls_api.ctx_use_cert_file = MULK_TLS_SYM(int (*)(void*, const char*, int), lib, "SSL_CTX_use_certificate_file");
    mulk_tls_api.ctx_use_key_file = MULK_TLS_SYM(int (*)(void*, const char*, int), lib, "SSL_CTX_use_PrivateKey_file");
    mulk_tls_api.ctx_check_key = MULK_TLS_SYM(int (*)(const void*), lib, "SSL_CTX_check_private_key");
    mulk_tls_api.ctx_set_def_verify = MULK_TLS_SYM(int (*)(void*), lib, "SSL_CTX_set_default_verify_paths");
    mulk_tls_api.ctx_load_verify = MULK_TLS_SYM(int (*)(void*, const char*, const char*), lib, "SSL_CTX_load_verify_locations");
    mulk_tls_api.ctx_set_verify = MULK_TLS_SYM(void (*)(void*, int, void*), lib, "SSL_CTX_set_verify");
    mulk_tls_api.ctx_set_alpn_protos = MULK_TLS_SYM(int (*)(void*, const unsigned char*, unsigned int), lib, "SSL_CTX_set_alpn_protos");
    mulk_tls_api.ctx_set_alpn_select_cb = MULK_TLS_SYM(void (*)(void*, mulk_alpn_select_cb_t, void*), lib, "SSL_CTX_set_alpn_select_cb");
    mulk_tls_api.ssl_new = MULK_TLS_SYM(void* (*)(void*), lib, "SSL_new");
    mulk_tls_api.ssl_free = MULK_TLS_SYM(void (*)(void*), lib, "SSL_free");
    mulk_tls_api.ssl_set_fd = MULK_TLS_SYM(int (*)(void*, int), lib, "SSL_set_fd");
    mulk_tls_api.ssl_ctrl = MULK_TLS_SYM(long (*)(void*, int, long, void*), lib, "SSL_ctrl");
    mulk_tls_api.ssl_accept = MULK_TLS_SYM(int (*)(void*), lib, "SSL_accept");
    mulk_tls_api.ssl_connect = MULK_TLS_SYM(int (*)(void*), lib, "SSL_connect");
    mulk_tls_api.ssl_read = MULK_TLS_SYM(int (*)(void*, void*, int), lib, "SSL_read");
    mulk_tls_api.ssl_write = MULK_TLS_SYM(int (*)(void*, const void*, int), lib, "SSL_write");
    mulk_tls_api.ssl_pending = MULK_TLS_SYM(int (*)(const void*), lib, "SSL_pending");
    mulk_tls_api.ssl_shutdown = MULK_TLS_SYM(int (*)(void*), lib, "SSL_shutdown");
    mulk_tls_api.ssl_get_error = MULK_TLS_SYM(int (*)(const void*, int), lib, "SSL_get_error");
    mulk_tls_api.ssl_get_version = MULK_TLS_SYM(const char* (*)(const void*), lib, "SSL_get_version");
    mulk_tls_api.ssl_get_verify_result = MULK_TLS_SYM(long (*)(const void*), lib, "SSL_get_verify_result");
    mulk_tls_api.ssl_get0_alpn = MULK_TLS_SYM(void (*)(const void*, const unsigned char**, unsigned int*), lib, "SSL_get0_alpn_selected");

    if (!mulk_tls_api.tls_server_method || !mulk_tls_api.tls_client_method ||
        !mulk_tls_api.ctx_new || !mulk_tls_api.ctx_free || !mulk_tls_api.ctx_ctrl ||
        !mulk_tls_api.ssl_new || !mulk_tls_api.ssl_free || !mulk_tls_api.ssl_set_fd ||
        !mulk_tls_api.ssl_accept || !mulk_tls_api.ssl_connect ||
        !mulk_tls_api.ssl_read || !mulk_tls_api.ssl_write || !mulk_tls_api.ssl_get_error) {
        MULK_TLS_CLOSE(lib);
        mulk_tls_api.lib = NULL;
        #undef MULK_TLS_SYM
        #undef MULK_TLS_CLOSE
        return;
    }
    #undef MULK_TLS_SYM
    #undef MULK_TLS_CLOSE
    if (mulk_tls_api.init_ssl) (void)mulk_tls_api.init_ssl(0, NULL);
    mulk_tls_api.ready = 1;
}

MULK_TLS_UNUSED static inline int mulk_tls_available(void) {
    pthread_once(&mulk_tls_once, mulk_tls_load_once);
    return mulk_tls_api.ready;
}

typedef struct {
    void* ctx;
    int is_server;
} MulkTlsCtx;

typedef struct {
    void* ssl;
    int fd;
} MulkTlsConn;

static int mulk_tls_server_alpn_cb(
    void* ssl, const unsigned char** out, unsigned char* outlen,
    const unsigned char* in, unsigned int inlen, void* arg
) {
    (void)ssl;
    (void)arg;
    /* Prefer h2 when offered, else http/1.1 */
    static const char* PREFS[2] = { "h2", "http/1.1" };
    for (int p = 0; p < 2; ++p) {
        size_t plen = strlen(PREFS[p]);
        unsigned int off = 0;
        while (off < inlen) {
            unsigned int elen = in[off];
            if (off + 1u + elen > inlen) break;
            if (elen == plen && memcmp(in + off + 1u, PREFS[p], plen) == 0) {
                *out = in + off + 1u;
                *outlen = (unsigned char)elen;
                return MULK_SSL_TLSEXT_ERR_OK;
            }
            off += 1u + elen;
        }
    }
    return MULK_SSL_TLSEXT_ERR_NOACK;
}

static inline int mulk_tls_wait_rw(int fd, int want_write, int timeout_ms) {
#if defined(_WIN32)
    WSAPOLLFD pfd;
    pfd.fd = (SOCKET)(uintptr_t)fd;
    pfd.events = want_write ? POLLWRNORM : POLLRDNORM;
    pfd.revents = 0;
    int r;
    do {
        r = WSAPoll(&pfd, 1, timeout_ms);
    } while (r < 0 && WSAGetLastError() == WSAEINTR);
    return r;
#else
    struct pollfd pfd;
    pfd.fd = fd;
    pfd.events = want_write ? POLLOUT : POLLIN;
    pfd.revents = 0;
    int r;
    do {
        r = poll(&pfd, 1, timeout_ms);
    } while (r < 0 && errno == EINTR);
    return r;
#endif
}

MULK_TLS_UNUSED static inline MulkTlsCtx* mulk_tls_server_ctx_new(const char* cert_pem, const char* key_pem) {
    if (!mulk_tls_available() || !cert_pem || !cert_pem[0] || !key_pem || !key_pem[0]) return NULL;
    const void* meth = mulk_tls_api.tls_server_method();
    if (!meth) return NULL;
    void* ctx = mulk_tls_api.ctx_new(meth);
    if (!ctx) return NULL;
    if (mulk_tls_api.ctx_ctrl(ctx, MULK_SSL_CTRL_SET_MIN_PROTO_VERSION, MULK_TLS_VERSION_1_3, NULL) <= 0) {
        mulk_tls_api.ctx_free(ctx);
        return NULL;
    }
    int cert_ok = mulk_tls_api.ctx_use_cert_chain
        ? mulk_tls_api.ctx_use_cert_chain(ctx, cert_pem)
        : (mulk_tls_api.ctx_use_cert_file ? mulk_tls_api.ctx_use_cert_file(ctx, cert_pem, MULK_SSL_FILETYPE_PEM) : 0);
    if (cert_ok <= 0 ||
        !mulk_tls_api.ctx_use_key_file ||
        mulk_tls_api.ctx_use_key_file(ctx, key_pem, MULK_SSL_FILETYPE_PEM) <= 0 ||
        (mulk_tls_api.ctx_check_key && mulk_tls_api.ctx_check_key(ctx) <= 0)) {
        mulk_tls_api.ctx_free(ctx);
        return NULL;
    }
    if (mulk_tls_api.ctx_set_alpn_select_cb) {
        mulk_tls_api.ctx_set_alpn_select_cb(ctx, mulk_tls_server_alpn_cb, NULL);
    }
    MulkTlsCtx* wrap = (MulkTlsCtx*)calloc(1, sizeof(MulkTlsCtx));
    if (!wrap) {
        mulk_tls_api.ctx_free(ctx);
        return NULL;
    }
    wrap->ctx = ctx;
    wrap->is_server = 1;
    return wrap;
}

MULK_TLS_UNUSED static inline MulkTlsCtx* mulk_tls_client_ctx_new(
    int verify_peer, const char* ca_file, const char* alpn_wire, size_t alpn_len
) {
    if (!mulk_tls_available()) return NULL;
    const void* meth = mulk_tls_api.tls_client_method();
    if (!meth) return NULL;
    void* ctx = mulk_tls_api.ctx_new(meth);
    if (!ctx) return NULL;
    if (mulk_tls_api.ctx_ctrl(ctx, MULK_SSL_CTRL_SET_MIN_PROTO_VERSION, MULK_TLS_VERSION_1_3, NULL) <= 0) {
        mulk_tls_api.ctx_free(ctx);
        return NULL;
    }
    if (verify_peer) {
        if (ca_file && ca_file[0] && mulk_tls_api.ctx_load_verify) {
            if (mulk_tls_api.ctx_load_verify(ctx, ca_file, NULL) <= 0) {
                mulk_tls_api.ctx_free(ctx);
                return NULL;
            }
        } else if (mulk_tls_api.ctx_set_def_verify) {
            (void)mulk_tls_api.ctx_set_def_verify(ctx);
        }
        if (mulk_tls_api.ctx_set_verify) {
            mulk_tls_api.ctx_set_verify(ctx, MULK_SSL_VERIFY_PEER, NULL);
        }
    } else if (mulk_tls_api.ctx_set_verify) {
        mulk_tls_api.ctx_set_verify(ctx, MULK_SSL_VERIFY_NONE, NULL);
    }
    if (alpn_wire && alpn_len > 0u && mulk_tls_api.ctx_set_alpn_protos) {
        (void)mulk_tls_api.ctx_set_alpn_protos(ctx, (const unsigned char*)alpn_wire, (unsigned int)alpn_len);
    }
    MulkTlsCtx* wrap = (MulkTlsCtx*)calloc(1, sizeof(MulkTlsCtx));
    if (!wrap) {
        mulk_tls_api.ctx_free(ctx);
        return NULL;
    }
    wrap->ctx = ctx;
    wrap->is_server = 0;
    return wrap;
}

MULK_TLS_UNUSED static inline void mulk_tls_ctx_free(MulkTlsCtx* wrap) {
    if (!wrap) return;
    if (wrap->ctx && mulk_tls_api.ctx_free) mulk_tls_api.ctx_free(wrap->ctx);
    free(wrap);
}

static inline MulkTlsConn* mulk_tls_handshake_loop(MulkTlsCtx* wrap, int fd, const char* sni_host, int is_server) {
    if (!wrap || !wrap->ctx || fd < 0 || !mulk_tls_available()) return NULL;
    void* ssl = mulk_tls_api.ssl_new(wrap->ctx);
    if (!ssl) return NULL;
    if (mulk_tls_api.ssl_set_fd(ssl, fd) <= 0) {
        mulk_tls_api.ssl_free(ssl);
        return NULL;
    }
    if (!is_server && sni_host && sni_host[0] && mulk_tls_api.ssl_ctrl) {
        (void)mulk_tls_api.ssl_ctrl(ssl, MULK_SSL_CTRL_SET_TLSEXT_HOSTNAME, MULK_TLSEXT_NAMETYPE_host_name, (void*)sni_host);
    }
    for (int step = 0; step < 64; ++step) {
        int rc = is_server ? mulk_tls_api.ssl_accept(ssl) : mulk_tls_api.ssl_connect(ssl);
        if (rc == 1) {
            MulkTlsConn* conn = (MulkTlsConn*)calloc(1, sizeof(MulkTlsConn));
            if (!conn) {
                mulk_tls_api.ssl_free(ssl);
                return NULL;
            }
            conn->ssl = ssl;
            conn->fd = fd;
            return conn;
        }
        int err = mulk_tls_api.ssl_get_error(ssl, rc);
        if (err == MULK_SSL_ERROR_WANT_READ || err == MULK_SSL_ERROR_WANT_WRITE) {
            if (mulk_tls_wait_rw(fd, err == MULK_SSL_ERROR_WANT_WRITE, 2000) <= 0) break;
            continue;
        }
        break;
    }
    mulk_tls_api.ssl_free(ssl);
    return NULL;
}

MULK_TLS_UNUSED static inline MulkTlsConn* mulk_tls_accept_fd(MulkTlsCtx* wrap, int fd) {
    return mulk_tls_handshake_loop(wrap, fd, NULL, 1);
}

MULK_TLS_UNUSED static inline MulkTlsConn* mulk_tls_connect_fd(MulkTlsCtx* wrap, int fd, const char* sni_host) {
    return mulk_tls_handshake_loop(wrap, fd, sni_host, 0);
}

MULK_TLS_UNUSED static inline int mulk_tls_pending_conn(MulkTlsConn* c) {
    if (!c || !c->ssl || !mulk_tls_api.ssl_pending) return 0;
    return mulk_tls_api.ssl_pending(c->ssl);
}

MULK_TLS_UNUSED static inline ssize_t mulk_tls_read_conn(MulkTlsConn* c, void* buf, size_t len) {
    if (!c || !c->ssl || !buf || len == 0u || !mulk_tls_api.ssl_read) return -1;
    int want = (len > 65536u) ? 65536 : (int)len;
    for (int tries = 0; tries < 32; ++tries) {
        int rc = mulk_tls_api.ssl_read(c->ssl, buf, want);
        if (rc > 0) return (ssize_t)rc;
        int err = mulk_tls_api.ssl_get_error(c->ssl, rc);
        if (err == MULK_SSL_ERROR_WANT_READ || err == MULK_SSL_ERROR_WANT_WRITE) {
            if (mulk_tls_wait_rw(c->fd, err == MULK_SSL_ERROR_WANT_WRITE, 5000) <= 0) return -1;
            continue;
        }
        return (rc == 0) ? 0 : -1;
    }
    return -1;
}

MULK_TLS_UNUSED static inline ssize_t mulk_tls_write_all_conn(MulkTlsConn* c, const void* buf, size_t len) {
    if (!c || !c->ssl || (!buf && len > 0u) || !mulk_tls_api.ssl_write) return -1;
    const uint8_t* p = (const uint8_t*)buf;
    size_t sent = 0;
    while (sent < len) {
        int chunk = ((len - sent) > 65536u) ? 65536 : (int)(len - sent);
        int rc = mulk_tls_api.ssl_write(c->ssl, p + sent, chunk);
        if (rc > 0) {
            sent += (size_t)rc;
            continue;
        }
        int err = mulk_tls_api.ssl_get_error(c->ssl, rc);
        if (err == MULK_SSL_ERROR_WANT_READ || err == MULK_SSL_ERROR_WANT_WRITE) {
            if (mulk_tls_wait_rw(c->fd, err == MULK_SSL_ERROR_WANT_WRITE, 5000) <= 0) return -1;
            continue;
        }
        return -1;
    }
    return (ssize_t)sent;
}

MULK_TLS_UNUSED static inline const char* mulk_tls_conn_version(MulkTlsConn* c) {
    if (!c || !c->ssl || !mulk_tls_api.ssl_get_version) return "";
    const char* v = mulk_tls_api.ssl_get_version(c->ssl);
    return v ? v : "";
}

MULK_TLS_UNUSED static inline int mulk_tls_url_param(
    const char* url, const char* key, char* out, size_t out_cap
) {
    if (!url || !key || !key[0] || !out || out_cap == 0u) return 0;
    out[0] = '\0';
    const char* q = strchr(url, '?');
    if (!q) return 0;
    size_t klen = strlen(key);
    const char* p = q + 1;
    while (*p) {
        const char* amp = strchr(p, '&');
        size_t span = amp ? (size_t)(amp - p) : strlen(p);
        if (span > klen && strncmp(p, key, klen) == 0 && p[klen] == '=') {
            size_t vlen = span - klen - 1u;
            if (vlen >= out_cap) vlen = out_cap - 1u;
            memcpy(out, p + klen + 1u, vlen);
            out[vlen] = '\0';
            return 1;
        }
        if (!amp) break;
        p = amp + 1;
    }
    return 0;
}

MULK_TLS_UNUSED static inline void mulk_tls_close_conn(MulkTlsConn* c) {
    if (!c) return;
    if (c->ssl) {
        if (mulk_tls_api.ssl_shutdown) (void)mulk_tls_api.ssl_shutdown(c->ssl);
        if (mulk_tls_api.ssl_free) mulk_tls_api.ssl_free(c->ssl);
    }
    free(c);
}

#endif
