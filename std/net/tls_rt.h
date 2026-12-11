// std/net/tls_rt.h
// Native TLS 1.3 Transport via POSIX dlopen("libssl") (OpenSSL 3.x / 4.x)
// with macOS Security.framework (SecureTransport) native fallback when libssl is absent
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
#include <sys/socket.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_TLS_UNUSED __attribute__((unused))
#else
#define MULK_TLS_UNUSED
#endif

#define MULK_TLS_VERSION_1_2 0x0303L
#define MULK_TLS_VERSION_1_3 0x0304L

/* Returns 1 when TLS 1.2 is explicitly enabled via MULK_TLS_MIN_VERSION=1.2 or MULK_TLS_ALLOW_TLS12=1; defaults to TLS 1.3 minimum across all backends. */
MULK_TLS_UNUSED static inline int mulk_tls_allow_tls12(void) {
    const char* mv = getenv("MULK_TLS_MIN_VERSION");
    if (mv && (strcmp(mv, "1.2") == 0 || strcmp(mv, "tls1.2") == 0 ||
               strcmp(mv, "TLS1.2") == 0 || strcmp(mv, "TLSv1.2") == 0 ||
               strcmp(mv, "12") == 0)) {
        return 1;
    }
    const char* a12 = getenv("MULK_TLS_ALLOW_TLS12");
    return (a12 && strcmp(a12, "1") == 0) ? 1 : 0;
}
#define MULK_SSL_CTRL_SET_TLSEXT_HOSTNAME 55
#define MULK_SSL_CTRL_SET_MIN_PROTO_VERSION 123
#define MULK_TLSEXT_NAMETYPE_host_name 0L
#define MULK_SSL_FILETYPE_PEM 1
#define MULK_SSL_VERIFY_NONE 0
#define MULK_SSL_VERIFY_PEER 1
/* X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS: `*` must be a whole left-most label (no `f*.example.com`). */
#define MULK_X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS 0x4U
#define MULK_SSL_ERROR_WANT_READ 2
#define MULK_SSL_ERROR_WANT_WRITE 3
#define MULK_SSL_TLSEXT_ERR_OK 0
#define MULK_SSL_TLSEXT_ERR_NOACK 3

typedef int (*mulk_alpn_select_cb_t)(
    void* ssl, const unsigned char** out, unsigned char* outlen,
    const unsigned char* in, unsigned int inlen, void* arg
);

typedef int32_t (*mulk_st_io_read_t)(const void* connection, void* data, size_t* data_len);
typedef int32_t (*mulk_st_io_write_t)(const void* connection, const void* data, size_t* data_len);

typedef struct {
    int attempted;
    int ready;
    int is_st;
    void* lib;
    void* st_sec_lib;
    void* st_cf_lib;
    /* OpenSSL / LibreSSL API */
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
    /* Peer identity checks (RFC 6125): expected DNS name or IP literal for client connections */
    int (*ssl_set1_host)(void*, const char*);
    void (*ssl_set_hostflags)(void*, unsigned int);
    void* (*ssl_get0_param)(void*);
    int (*param_set1_ip_asc)(void*, const char*);
    /* Apple Security.framework (SecureTransport) + CoreFoundation fallback API */
    void* (*st_create_ctx)(const void*, int, int);
    int32_t (*st_set_io)(void*, mulk_st_io_read_t, mulk_st_io_write_t);
    int32_t (*st_set_conn)(void*, const void*);
    int32_t (*st_set_peer_domain)(void*, const char*, size_t);
    int32_t (*st_set_session_opt)(void*, int, uint8_t);
    int32_t (*st_set_min_ver)(void*, int);
    int32_t (*st_set_alpn)(void*, const void*);
    int32_t (*st_handshake)(void*);
    int32_t (*st_read)(void*, void*, size_t, size_t*);
    int32_t (*st_write)(void*, const void*, size_t, size_t*);
    int32_t (*st_get_buffered_read)(void*, size_t*);
    int32_t (*st_get_neg_proto)(void*, int*);
    int32_t (*st_close)(void*);
    int32_t (*st_copy_peer_trust)(void*, const void**);
    const void* (*sec_cert_create)(const void*, const void*);
    int32_t (*sec_trust_set_anchors)(const void*, const void*);
    int32_t (*sec_trust_set_anchors_only)(const void*, uint8_t);
    uint8_t (*sec_trust_eval_err)(const void*, const void**);
    int32_t (*sec_trust_eval)(const void*, uint32_t*);
    void (*cf_release)(const void*);
    const void* (*cf_data_create)(const void*, const uint8_t*, long);
    const void* (*cf_str_create)(const void*, const char*, uint32_t);
    const void* (*cf_arr_create)(const void*, const void**, long, const void*);
    const void* cf_arr_callbacks;
} MulkTlsApi;

MULK_TLS_UNUSED static MulkTlsApi mulk_tls_api;
MULK_TLS_UNUSED static pthread_once_t mulk_tls_once = PTHREAD_ONCE_INIT;

#if defined(__APPLE__)
static int mulk_tls_load_apple_st(void) {
    void* sec = dlopen("/System/Library/Frameworks/Security.framework/Security", RTLD_LAZY | RTLD_LOCAL);
    void* cf = dlopen("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation", RTLD_LAZY | RTLD_LOCAL);
    if (!sec || !cf) {
        if (sec) dlclose(sec);
        if (cf) dlclose(cf);
        return 0;
    }
    #define MULK_ST_SYM(fn_t, libp, name) ((fn_t)dlsym((libp), (name)))
    mulk_tls_api.st_create_ctx = MULK_ST_SYM(void* (*)(const void*, int, int), sec, "SSLCreateContext");
    mulk_tls_api.st_set_io = MULK_ST_SYM(int32_t (*)(void*, mulk_st_io_read_t, mulk_st_io_write_t), sec, "SSLSetIOFuncs");
    mulk_tls_api.st_set_conn = MULK_ST_SYM(int32_t (*)(void*, const void*), sec, "SSLSetConnection");
    mulk_tls_api.st_set_peer_domain = MULK_ST_SYM(int32_t (*)(void*, const char*, size_t), sec, "SSLSetPeerDomainName");
    mulk_tls_api.st_set_session_opt = MULK_ST_SYM(int32_t (*)(void*, int, uint8_t), sec, "SSLSetSessionOption");
    mulk_tls_api.st_set_min_ver = MULK_ST_SYM(int32_t (*)(void*, int), sec, "SSLSetProtocolVersionMin");
    mulk_tls_api.st_set_alpn = MULK_ST_SYM(int32_t (*)(void*, const void*), sec, "SSLSetALPNProtocols");
    mulk_tls_api.st_handshake = MULK_ST_SYM(int32_t (*)(void*), sec, "SSLHandshake");
    mulk_tls_api.st_read = MULK_ST_SYM(int32_t (*)(void*, void*, size_t, size_t*), sec, "SSLRead");
    mulk_tls_api.st_write = MULK_ST_SYM(int32_t (*)(void*, const void*, size_t, size_t*), sec, "SSLWrite");
    mulk_tls_api.st_get_buffered_read = MULK_ST_SYM(int32_t (*)(void*, size_t*), sec, "SSLGetBufferedReadSize");
    mulk_tls_api.st_get_neg_proto = MULK_ST_SYM(int32_t (*)(void*, int*), sec, "SSLGetNegotiatedProtocolVersion");
    mulk_tls_api.st_close = MULK_ST_SYM(int32_t (*)(void*), sec, "SSLClose");
    mulk_tls_api.st_copy_peer_trust = MULK_ST_SYM(int32_t (*)(void*, const void**), sec, "SSLCopyPeerTrust");
    mulk_tls_api.sec_cert_create = MULK_ST_SYM(const void* (*)(const void*, const void*), sec, "SecCertificateCreateWithData");
    mulk_tls_api.sec_trust_set_anchors = MULK_ST_SYM(int32_t (*)(const void*, const void*), sec, "SecTrustSetAnchorCertificates");
    mulk_tls_api.sec_trust_set_anchors_only = MULK_ST_SYM(int32_t (*)(const void*, uint8_t), sec, "SecTrustSetAnchorCertificatesOnly");
    mulk_tls_api.sec_trust_eval_err = MULK_ST_SYM(uint8_t (*)(const void*, const void**), sec, "SecTrustEvaluateWithError");
    mulk_tls_api.sec_trust_eval = MULK_ST_SYM(int32_t (*)(const void*, uint32_t*), sec, "SecTrustEvaluate");
    mulk_tls_api.cf_release = MULK_ST_SYM(void (*)(const void*), cf, "CFRelease");
    mulk_tls_api.cf_data_create = MULK_ST_SYM(const void* (*)(const void*, const uint8_t*, long), cf, "CFDataCreate");
    mulk_tls_api.cf_str_create = MULK_ST_SYM(const void* (*)(const void*, const char*, uint32_t), cf, "CFStringCreateWithCString");
    mulk_tls_api.cf_arr_create = MULK_ST_SYM(const void* (*)(const void*, const void**, long, const void*), cf, "CFArrayCreate");
    mulk_tls_api.cf_arr_callbacks = dlsym(cf, "kCFTypeArrayCallBacks");
    #undef MULK_ST_SYM
    if (!mulk_tls_api.st_create_ctx || !mulk_tls_api.st_set_io || !mulk_tls_api.st_set_conn ||
        !mulk_tls_api.st_set_peer_domain || !mulk_tls_api.st_handshake ||
        !mulk_tls_api.st_read || !mulk_tls_api.st_write || !mulk_tls_api.st_close ||
        !mulk_tls_api.cf_release) {
        dlclose(sec);
        dlclose(cf);
        return 0;
    }
    mulk_tls_api.st_sec_lib = sec;
    mulk_tls_api.st_cf_lib = cf;
    mulk_tls_api.is_st = 1;
    mulk_tls_api.ready = 1;
    return 1;
}
#endif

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
    const char* backend = getenv("MULK_TLS_BACKEND");
    int force_native = backend && (strcmp(backend, "native") == 0 ||
                                   strcmp(backend, "apple") == 0 ||
                                   strcmp(backend, "securetransport") == 0);
    void* lib = NULL;
#if defined(_WIN32)
    (void)force_native;
    for (size_t i = 0; i < sizeof(LIBSSL_CANDS) / sizeof(LIBSSL_CANDS[0]); ++i) {
        lib = (void*)LoadLibraryA(LIBSSL_CANDS[i]);
        if (lib) break;
    }
    #define MULK_TLS_SYM(fn_t, libp, name) ((fn_t)(void*)(uintptr_t)GetProcAddress((HMODULE)(libp), (name)))
    #define MULK_TLS_CLOSE(libp) FreeLibrary((HMODULE)(libp))
#else
    if (!force_native) {
        for (size_t i = 0; i < sizeof(LIBSSL_CANDS) / sizeof(LIBSSL_CANDS[0]); ++i) {
            lib = dlopen(LIBSSL_CANDS[i], RTLD_LAZY | RTLD_LOCAL);
            if (lib) break;
        }
    }
    #define MULK_TLS_SYM(fn_t, libp, name) ((fn_t)dlsym((libp), (name)))
    #define MULK_TLS_CLOSE(libp) dlclose((libp))
#endif
    if (!lib) {
#if defined(__APPLE__)
        (void)mulk_tls_load_apple_st();
#endif
        return;
    }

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
    mulk_tls_api.ssl_set1_host = MULK_TLS_SYM(int (*)(void*, const char*), lib, "SSL_set1_host");
    mulk_tls_api.ssl_set_hostflags = MULK_TLS_SYM(void (*)(void*, unsigned int), lib, "SSL_set_hostflags");
    mulk_tls_api.ssl_get0_param = MULK_TLS_SYM(void* (*)(void*), lib, "SSL_get0_param");
    /* X509_VERIFY_PARAM_set1_ip_asc lives in libcrypto; dlsym on the libssl handle also searches its
       dependencies. When it is unavailable, OpenSSL >= 3.0 SSL_set1_host still matches IP literals. */
    mulk_tls_api.param_set1_ip_asc = MULK_TLS_SYM(int (*)(void*, const char*), lib, "X509_VERIFY_PARAM_set1_ip_asc");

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
    int is_st;
    int verify_peer;
    int allow_tls12;
    const void* st_ca_array;
    char alpn_str[64];
} MulkTlsCtx;

typedef struct {
    void* ssl;
    int fd;
    int is_st;
    int last_io_dir; /* 0 = read, 1 = write */
} MulkTlsConn;

#if defined(__APPLE__)
static int32_t mulk_tls_st_read_cb(const void* connection, void* data, size_t* data_len) {
    MulkTlsConn* conn = (MulkTlsConn*)(uintptr_t)connection;
    if (!conn || conn->fd < 0 || !data || !data_len) return -50; /* paramErr */
    conn->last_io_dir = 0;
    size_t want = *data_len;
    size_t done = 0u;
    uint8_t* p = (uint8_t*)data;
    while (done < want) {
        ssize_t n = recv(conn->fd, p + done, want - done, 0);
        if (n > 0) {
            done += (size_t)n;
            continue;
        }
        if (n == 0) {
            *data_len = done;
            return (done > 0u) ? 0 : -9805; /* errSSLClosedGraceful */
        }
        if (errno == EINTR) continue;
        *data_len = done;
        if (errno == EAGAIN || errno == EWOULDBLOCK) return -9803; /* errSSLWouldBlock */
        return -9806; /* errSSLClosedAbort */
    }
    *data_len = done;
    return 0;
}

static int32_t mulk_tls_st_write_cb(const void* connection, const void* data, size_t* data_len) {
    MulkTlsConn* conn = (MulkTlsConn*)(uintptr_t)connection;
    if (!conn || conn->fd < 0 || !data || !data_len) return -50;
    conn->last_io_dir = 1;
    size_t want = *data_len;
    size_t done = 0u;
    const uint8_t* p = (const uint8_t*)data;
    while (done < want) {
        ssize_t n = send(conn->fd, p + done, want - done, 0);
        if (n > 0) {
            done += (size_t)n;
            continue;
        }
        if (n < 0 && errno == EINTR) continue;
        *data_len = done;
        if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) return -9803; /* errSSLWouldBlock */
        return -9806; /* errSSLClosedAbort */
    }
    *data_len = done;
    return 0;
}
#endif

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
    if (!mulk_tls_available() || mulk_tls_api.is_st || !cert_pem || !cert_pem[0] || !key_pem || !key_pem[0]) return NULL;
    const void* meth = mulk_tls_api.tls_server_method();
    if (!meth) return NULL;
    void* ctx = mulk_tls_api.ctx_new(meth);
    if (!ctx) return NULL;
    long min_ver = mulk_tls_allow_tls12() ? MULK_TLS_VERSION_1_2 : MULK_TLS_VERSION_1_3;
    if (mulk_tls_api.ctx_ctrl(ctx, MULK_SSL_CTRL_SET_MIN_PROTO_VERSION, min_ver, NULL) <= 0) {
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

#if defined(__APPLE__)
static inline int mulk_tls_b64_val(unsigned char c) {
    if (c >= 'A' && c <= 'Z') return c - 'A';
    if (c >= 'a' && c <= 'z') return (c - 'a') + 26;
    if (c >= '0' && c <= '9') return (c - '0') + 52;
    if (c == '+') return 62;
    if (c == '/') return 63;
    return -1;
}

static inline size_t mulk_tls_b64_decode(const char* src, size_t slen, uint8_t* dst, size_t dst_cap) {
    uint32_t acc = 0;
    int bits = 0;
    size_t out_n = 0;
    for (size_t i = 0; i < slen; ++i) {
        unsigned char c = (unsigned char)src[i];
        if (c == '=' || c == '\r' || c == '\n' || c == ' ' || c == '\t') continue;
        int v = mulk_tls_b64_val(c);
        if (v < 0) return 0;
        acc = (acc << 6) | (uint32_t)v;
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            if (out_n >= dst_cap) return 0;
            dst[out_n++] = (uint8_t)((acc >> bits) & 0xffu);
        }
    }
    return out_n;
}

static inline const void* mulk_tls_st_load_ca_array(const char* ca_file) {
    if (!ca_file || !ca_file[0] || !mulk_tls_api.sec_cert_create ||
        !mulk_tls_api.cf_data_create || !mulk_tls_api.cf_arr_create ||
        !mulk_tls_api.st_copy_peer_trust || !mulk_tls_api.sec_trust_set_anchors ||
        !mulk_tls_api.sec_trust_set_anchors_only ||
        (!mulk_tls_api.sec_trust_eval_err && !mulk_tls_api.sec_trust_eval)) {
        return NULL;
    }
    FILE* fp = fopen(ca_file, "rb");
    if (!fp) return NULL;
    if (fseek(fp, 0, SEEK_END) != 0) { fclose(fp); return NULL; }
    long fsz = ftell(fp);
    if (fsz <= 0 || fsz > 2 * 1024 * 1024) { fclose(fp); return NULL; }
    if (fseek(fp, 0, SEEK_SET) != 0) { fclose(fp); return NULL; }
    char* pem = (char*)malloc((size_t)fsz + 1u);
    if (!pem) { fclose(fp); return NULL; }
    size_t nread = fread(pem, 1u, (size_t)fsz, fp);
    fclose(fp);
    pem[nread] = '\0';

    const void* certs[64];
    long cert_count = 0;
    const char* cur = pem;
    const char* begin_tag = "-----BEGIN CERTIFICATE-----";
    const char* end_tag = "-----END CERTIFICATE-----";
    size_t begin_len = strlen(begin_tag);
    uint8_t* der = (uint8_t*)malloc(65536u);
    if (!der) { free(pem); return NULL; }

    int found_pem = 0;
    int parse_err = 0;
    while (cert_count < 64) {
        const char* b = strstr(cur, begin_tag);
        if (!b) break;
        found_pem = 1;
        b += begin_len;
        const char* e = strstr(b, end_tag);
        if (!e) { parse_err = 1; break; }
        size_t der_len = mulk_tls_b64_decode(b, (size_t)(e - b), der, 65536u);
        if (der_len == 0u) { parse_err = 1; break; }
        const void* cf_d = mulk_tls_api.cf_data_create(NULL, der, (long)der_len);
        const void* sc = cf_d ? mulk_tls_api.sec_cert_create(NULL, cf_d) : NULL;
        if (cf_d) mulk_tls_api.cf_release(cf_d);
        if (!sc) { parse_err = 1; break; }
        certs[cert_count++] = sc;
        cur = e + strlen(end_tag);
    }
    if (!found_pem && !parse_err && nread > 0u) {
        const void* cf_d = mulk_tls_api.cf_data_create(NULL, (const uint8_t*)pem, (long)nread);
        const void* sc = cf_d ? mulk_tls_api.sec_cert_create(NULL, cf_d) : NULL;
        if (cf_d) mulk_tls_api.cf_release(cf_d);
        if (sc) certs[cert_count++] = sc;
        else parse_err = 1;
    }
    free(der);
    free(pem);
    if (parse_err || cert_count == 0) {
        for (long i = 0; i < cert_count; ++i) mulk_tls_api.cf_release(certs[i]);
        return NULL;
    }
    const void* arr = mulk_tls_api.cf_arr_create(NULL, certs, cert_count, mulk_tls_api.cf_arr_callbacks);
    for (long i = 0; i < cert_count; ++i) mulk_tls_api.cf_release(certs[i]);
    return arr;
}
#endif

MULK_TLS_UNUSED static inline MulkTlsCtx* mulk_tls_client_ctx_new(
    int verify_peer, const char* ca_file, const char* alpn_wire, size_t alpn_len
) {
    if (!mulk_tls_available()) return NULL;
    int allow_tls12 = mulk_tls_allow_tls12();
    if (mulk_tls_api.is_st) {
#if defined(__APPLE__)
        /* Enforce identical default policy across backends: SecureTransport maxes at TLS 1.2, so reject unless TLS 1.2 is explicitly opted in. */
        if (!allow_tls12) return NULL;
        const void* st_cas = NULL;
        if (verify_peer && ca_file && ca_file[0]) {
            st_cas = mulk_tls_st_load_ca_array(ca_file);
            if (!st_cas) return NULL; /* fail closed if custom CA cannot be parsed/pinned */
        }
        MulkTlsCtx* wrap = (MulkTlsCtx*)calloc(1, sizeof(MulkTlsCtx));
        if (!wrap) {
            if (st_cas) mulk_tls_api.cf_release(st_cas);
            return NULL;
        }
        wrap->ctx = (void*)1; /* sentinel config handle for SecureTransport per-conn context */
        wrap->is_server = 0;
        wrap->is_st = 1;
        wrap->verify_peer = verify_peer ? 1 : 0;
        wrap->allow_tls12 = allow_tls12;
        wrap->st_ca_array = st_cas;
        if (alpn_wire && alpn_len >= 2u) {
            size_t plen = (unsigned char)alpn_wire[0];
            if (plen > 0u && 1u + plen <= alpn_len && plen < sizeof(wrap->alpn_str)) {
                memcpy(wrap->alpn_str, alpn_wire + 1u, plen);
                wrap->alpn_str[plen] = '\0';
            }
        }
        return wrap;
#else
        (void)ca_file;
        (void)alpn_wire;
        (void)alpn_len;
        (void)verify_peer;
        return NULL;
#endif
    }
    const void* meth = mulk_tls_api.tls_client_method();
    if (!meth) return NULL;
    void* ctx = mulk_tls_api.ctx_new(meth);
    if (!ctx) return NULL;
    long min_ver = allow_tls12 ? MULK_TLS_VERSION_1_2 : MULK_TLS_VERSION_1_3;
    if (mulk_tls_api.ctx_ctrl(ctx, MULK_SSL_CTRL_SET_MIN_PROTO_VERSION, min_ver, NULL) <= 0) {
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
    wrap->verify_peer = verify_peer ? 1 : 0; /* P0-27: the handshake keys hostname checks off this */
    wrap->allow_tls12 = allow_tls12;
    return wrap;
}

MULK_TLS_UNUSED static inline void mulk_tls_ctx_free(MulkTlsCtx* wrap) {
    if (!wrap) return;
    if (wrap->st_ca_array && mulk_tls_api.cf_release) {
        mulk_tls_api.cf_release(wrap->st_ca_array);
        wrap->st_ca_array = NULL;
    }
    if (!wrap->is_st && wrap->ctx && mulk_tls_api.ctx_free) mulk_tls_api.ctx_free(wrap->ctx);
    free(wrap);
}

#if defined(__APPLE__)
static inline MulkTlsConn* mulk_tls_st_connect_fd(MulkTlsCtx* wrap, int fd, const char* sni_host) {
    if (!wrap || fd < 0 || !mulk_tls_api.is_st || !wrap->allow_tls12) return NULL;
    MulkTlsConn* conn = (MulkTlsConn*)calloc(1, sizeof(MulkTlsConn));
    if (!conn) return NULL;
    conn->fd = fd;
    conn->is_st = 1;
    void* st = mulk_tls_api.st_create_ctx(NULL, 1 /* kSSLClientSide */, 0 /* kSSLStreamType */);
    if (!st) {
        free(conn);
        return NULL;
    }
    if (mulk_tls_api.st_set_io(st, mulk_tls_st_read_cb, mulk_tls_st_write_cb) != 0 ||
        mulk_tls_api.st_set_conn(st, conn) != 0) {
        mulk_tls_api.cf_release(st);
        free(conn);
        return NULL;
    }
    int req_min = wrap->allow_tls12 ? 8 /* kTLSProtocol12 */ : 10 /* kTLSProtocol13 */;
    if (!mulk_tls_api.st_set_min_ver || mulk_tls_api.st_set_min_ver(st, req_min) != 0) {
        mulk_tls_api.cf_release(st);
        free(conn);
        return NULL;
    }
    if ((!wrap->verify_peer || wrap->st_ca_array) && mulk_tls_api.st_set_session_opt) {
        if (mulk_tls_api.st_set_session_opt(st, 0 /* kSSLSessionOptionBreakOnServerAuth */, 1) != 0) {
            mulk_tls_api.cf_release(st);
            free(conn);
            return NULL;
        }
    } else if (wrap->st_ca_array && !mulk_tls_api.st_set_session_opt) {
        mulk_tls_api.cf_release(st);
        free(conn);
        return NULL;
    }
    /* P0-27: SecureTransport only checks the certificate name when a peer domain is set, so a
       verified connection without one (or where setting it fails) must not proceed. */
    int peer_domain_ok = (sni_host && sni_host[0] && mulk_tls_api.st_set_peer_domain &&
                          mulk_tls_api.st_set_peer_domain(st, sni_host, strlen(sni_host)) == 0);
    if (wrap->verify_peer && !peer_domain_ok) {
        mulk_tls_api.cf_release(st);
        free(conn);
        return NULL;
    }
    if (wrap->alpn_str[0] && mulk_tls_api.st_set_alpn && mulk_tls_api.cf_str_create && mulk_tls_api.cf_arr_create) {
        const void* s = mulk_tls_api.cf_str_create(NULL, wrap->alpn_str, 0x08000100U);
        if (s) {
            const void* arr = mulk_tls_api.cf_arr_create(NULL, &s, 1, mulk_tls_api.cf_arr_callbacks);
            if (arr) {
                (void)mulk_tls_api.st_set_alpn(st, arr);
                mulk_tls_api.cf_release(arr);
            }
            mulk_tls_api.cf_release(s);
        }
    }
    for (int step = 0; step < 128; ++step) {
        int32_t rc = mulk_tls_api.st_handshake(st);
        if (rc == 0) {
            conn->ssl = st;
            return conn;
        }
        if (rc == -9841 /* errSSLPeerAuthCompleted */) {
            if (!wrap->verify_peer) {
                continue;
            }
            if (wrap->st_ca_array) {
                const void* trust = NULL;
                int trust_ok = 0;
                if (mulk_tls_api.st_copy_peer_trust &&
                    mulk_tls_api.sec_trust_set_anchors &&
                    mulk_tls_api.sec_trust_set_anchors_only &&
                    mulk_tls_api.st_copy_peer_trust(st, &trust) == 0 &&
                    trust) {
                    if (mulk_tls_api.sec_trust_set_anchors(trust, wrap->st_ca_array) == 0 &&
                        mulk_tls_api.sec_trust_set_anchors_only(trust, 1) == 0) {
                        if (mulk_tls_api.sec_trust_eval_err) {
                            trust_ok = mulk_tls_api.sec_trust_eval_err(trust, NULL) ? 1 : 0;
                        } else if (mulk_tls_api.sec_trust_eval) {
                            uint32_t tres = 0;
                            if (mulk_tls_api.sec_trust_eval(trust, &tres) == 0) {
                                trust_ok = (tres == 1u || tres == 4u) ? 1 : 0;
                            }
                        }
                    }
                    mulk_tls_api.cf_release(trust);
                }
                if (!trust_ok) break;
                continue;
            }
        }
        if (rc == -9803 /* errSSLWouldBlock */) {
            if (mulk_tls_wait_rw(fd, conn->last_io_dir, 2000) <= 0) break;
            continue;
        }
        break;
    }
    (void)mulk_tls_api.st_close(st);
    mulk_tls_api.cf_release(st);
    free(conn);
    return NULL;
}
#endif

/* 1 when `host` is an IPv4 dotted quad or an IPv6 literal (optionally bracketed). DNS names never
   contain ':' and always contain a non-digit label character, so this split is unambiguous;
   OpenSSL re-parses the literal and rejects malformed addresses. */
MULK_TLS_UNUSED static inline int mulk_tls_host_is_ip_literal(const char* host) {
    if (!host || !host[0]) return 0;
    if (strchr(host, ':')) return 1;
    int dots = 0;
    for (const char* p = host; *p; ++p) {
        if (*p == '.') {
            ++dots;
        } else if (*p < '0' || *p > '9') {
            return 0;
        }
    }
    return dots == 3;
}

/* Binds the expected peer identity to `ssl` so the handshake fails unless the certificate matches
   `host` (DNS SAN/CN with whole-label wildcards only, or an IP SAN for IP literals).
   Returns 1 on success, 0 when the identity cannot be enforced (caller must fail closed). */
MULK_TLS_UNUSED static inline int mulk_tls_set_expected_host(void* ssl, const char* host) {
    if (!ssl || !host || !host[0]) return 0;
    if (mulk_tls_host_is_ip_literal(host)) {
        char ip[64];
        size_t n = strlen(host);
        if (host[0] == '[' && n >= 2 && host[n - 1] == ']') {
            host += 1;
            n -= 2;
        }
        if (n == 0 || n >= sizeof(ip)) return 0;
        memcpy(ip, host, n);
        ip[n] = '\0';
        if (mulk_tls_api.ssl_get0_param && mulk_tls_api.param_set1_ip_asc) {
            void* param = mulk_tls_api.ssl_get0_param(ssl);
            return (param && mulk_tls_api.param_set1_ip_asc(param, ip) == 1) ? 1 : 0;
        }
        return (mulk_tls_api.ssl_set1_host && mulk_tls_api.ssl_set1_host(ssl, ip) == 1) ? 1 : 0;
    }
    if (!mulk_tls_api.ssl_set1_host) return 0;
    if (mulk_tls_api.ssl_set_hostflags) {
        mulk_tls_api.ssl_set_hostflags(ssl, MULK_X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS);
    }
    return mulk_tls_api.ssl_set1_host(ssl, host) == 1 ? 1 : 0;
}

static inline MulkTlsConn* mulk_tls_handshake_loop(MulkTlsCtx* wrap, int fd, const char* sni_host, int is_server) {
    if (!wrap || !wrap->ctx || fd < 0 || !mulk_tls_available()) return NULL;
#if defined(__APPLE__)
    if (wrap->is_st) {
        return is_server ? NULL : mulk_tls_st_connect_fd(wrap, fd, sni_host);
    }
#endif
    void* ssl = mulk_tls_api.ssl_new(wrap->ctx);
    if (!ssl) return NULL;
    if (mulk_tls_api.ssl_set_fd(ssl, fd) <= 0) {
        mulk_tls_api.ssl_free(ssl);
        return NULL;
    }
    if (!is_server && wrap->verify_peer && !mulk_tls_set_expected_host(ssl, sni_host)) {
        /* P0-27: never complete a verified client handshake without a hostname/IP identity check. */
        mulk_tls_api.ssl_free(ssl);
        return NULL;
    }
    /* RFC 6066: SNI carries DNS names only, never IP literals. */
    if (!is_server && sni_host && sni_host[0] && !mulk_tls_host_is_ip_literal(sni_host) && mulk_tls_api.ssl_ctrl) {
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
    if (!c || !c->ssl) return 0;
#if defined(__APPLE__)
    if (c->is_st) {
        size_t sz = 0u;
        if (mulk_tls_api.st_get_buffered_read && mulk_tls_api.st_get_buffered_read(c->ssl, &sz) == 0) {
            return (int)sz;
        }
        return 0;
    }
#endif
    if (!mulk_tls_api.ssl_pending) return 0;
    return mulk_tls_api.ssl_pending(c->ssl);
}

MULK_TLS_UNUSED static inline ssize_t mulk_tls_read_conn(MulkTlsConn* c, void* buf, size_t len) {
    if (!c || !c->ssl || !buf || len == 0u) return -1;
#if defined(__APPLE__)
    if (c->is_st) {
        size_t want = (len > 65536u) ? 65536u : len;
        for (int tries = 0; tries < 32; ++tries) {
            size_t got = 0u;
            int32_t rc = mulk_tls_api.st_read(c->ssl, buf, want, &got);
            if (got > 0u) return (ssize_t)got;
            if (rc == -9805 /* errSSLClosedGraceful */) return 0;
            if (rc == -9803 /* errSSLWouldBlock */) {
                if (mulk_tls_wait_rw(c->fd, 0, 5000) <= 0) return -1;
                continue;
            }
            return -1;
        }
        return -1;
    }
#endif
    if (!mulk_tls_api.ssl_read) return -1;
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
    if (!c || !c->ssl || (!buf && len > 0u)) return -1;
#if defined(__APPLE__)
    if (c->is_st) {
        const uint8_t* p = (const uint8_t*)buf;
        size_t sent = 0u;
        while (sent < len) {
            size_t chunk = ((len - sent) > 65536u) ? 65536u : (len - sent);
            size_t wrote = 0u;
            int32_t rc = mulk_tls_api.st_write(c->ssl, p + sent, chunk, &wrote);
            if (wrote > 0u) sent += wrote;
            if (rc == 0) continue;
            if (rc == -9803 /* errSSLWouldBlock */) {
                if (mulk_tls_wait_rw(c->fd, 1, 5000) <= 0) return -1;
                continue;
            }
            return -1;
        }
        return (ssize_t)sent;
    }
#endif
    if (!mulk_tls_api.ssl_write) return -1;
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
    if (!c || !c->ssl) return "";
#if defined(__APPLE__)
    if (c->is_st) {
        int proto = 0;
        if (mulk_tls_api.st_get_neg_proto && mulk_tls_api.st_get_neg_proto(c->ssl, &proto) == 0) {
            if (proto == 10) return "TLSv1.3";
            if (proto == 8) return "TLSv1.2";
        }
        return "TLSv1.2";
    }
#endif
    if (!mulk_tls_api.ssl_get_version) return "";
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
#if defined(__APPLE__)
        if (c->is_st) {
            if (mulk_tls_api.st_close) (void)mulk_tls_api.st_close(c->ssl);
            if (mulk_tls_api.cf_release) mulk_tls_api.cf_release(c->ssl);
            free(c);
            return;
        }
#endif
        if (mulk_tls_api.ssl_shutdown) (void)mulk_tls_api.ssl_shutdown(c->ssl);
        if (mulk_tls_api.ssl_free) mulk_tls_api.ssl_free(c->ssl);
    }
    free(c);
}

#endif
