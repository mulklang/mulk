// std/os/os_rt.h
// POSIX OS, Process, CLI Args & Host Runtime for Linux & macOS Servers
#ifndef MULK_OS_RT_H
#define MULK_OS_RT_H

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
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#include <direct.h>
#include <process.h>
#else
#include <sys/wait.h>
#include <unistd.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_OS_UNUSED __attribute__((unused))
#else
#define MULK_OS_UNUSED
#endif

#ifndef MULK_OS_ARGV_DEFINED
#define MULK_OS_ARGV_DEFINED 1
MULK_OS_UNUSED static int mulk_os_argc = 0;
MULK_OS_UNUSED static char** mulk_os_argv = NULL;
#endif

#if defined(_MSC_VER) && !defined(__clang__)
#define MULK_OS_TLS __declspec(thread)
#else
#define MULK_OS_TLS _Thread_local
#endif

MULK_OS_UNUSED static MULK_OS_TLS char mulk_os_slots[4][1024];
MULK_OS_UNUSED static MULK_OS_TLS size_t mulk_os_slot = 0u;

static inline char* mulk_os_next_slot(void) {
    char* b = mulk_os_slots[mulk_os_slot];
    mulk_os_slot = (mulk_os_slot + 1u) % 4u;
    b[0] = '\0';
    return b;
}

MULK_OS_UNUSED static inline int64_t mulk_os_args_count(void) {
    return (int64_t)(mulk_os_argc > 0 ? mulk_os_argc : 0);
}

MULK_OS_UNUSED static inline const char* mulk_os_arg_at(int64_t idx) {
    if (!mulk_os_argv || idx < 0 || idx >= (int64_t)mulk_os_argc) return "";
    return mulk_os_argv[idx] ? mulk_os_argv[idx] : "";
}

MULK_OS_UNUSED static inline const char* mulk_os_cwd(void) {
    char* out = mulk_os_next_slot();
#if defined(_WIN32)
    if (!_getcwd(out, 1024)) out[0] = '\0';
#else
    if (!getcwd(out, 1024u)) out[0] = '\0';
#endif
    return out;
}

MULK_OS_UNUSED static inline const char* mulk_os_hostname(void) {
    char* out = mulk_os_next_slot();
#if defined(_WIN32)
    DWORD cap = 1023u;
    if (!GetComputerNameA(out, &cap)) out[0] = '\0';
#else
    if (gethostname(out, 1023u) != 0) out[0] = '\0';
#endif
    out[1023] = '\0';
    return out;
}

MULK_OS_UNUSED static inline int64_t mulk_os_pid(void) {
#if defined(_WIN32)
    return (int64_t)_getpid();
#else
    return (int64_t)getpid();
#endif
}

MULK_OS_UNUSED static inline const char* mulk_os_platform(void) {
#if defined(__linux__)
    return "linux";
#elif defined(__APPLE__)
    return "macos";
#elif defined(__FreeBSD__)
    return "freebsd";
#elif defined(_WIN32)
    return "windows";
#else
    return "posix";
#endif
}

MULK_OS_UNUSED static inline const char* mulk_os_arch(void) {
#if defined(__aarch64__) || defined(_M_ARM64)
    return "arm64";
#elif defined(__x86_64__) || defined(_M_X64)
    return "x86_64";
#elif defined(__riscv)
    return "riscv64";
#else
    return "unknown";
#endif
}

MULK_OS_UNUSED static inline int64_t mulk_os_set_env(const char* key, const char* val) {
    if (!key || !key[0] || !val) return -1;
#if defined(_WIN32)
    return _putenv_s(key, val) == 0 ? 0 : -1;
#else
    return setenv(key, val, 1) == 0 ? 0 : -1;
#endif
}

MULK_OS_UNUSED static inline int64_t mulk_os_exec_status(const char* cmd) {
    if (!cmd || !cmd[0]) return -1;
    int rc = system(cmd);
    if (rc < 0) return -1;
#if defined(_WIN32)
    return (int64_t)rc;
#else
    if (WIFEXITED(rc)) return (int64_t)WEXITSTATUS(rc);
    return -1;
#endif
}

MULK_OS_UNUSED static inline int64_t mulk_os_exec_replace(const char* path) {
    if (!path || !path[0]) return -1;
#if defined(_WIN32)
    return mulk_os_exec_status(path);
#else
    (void)execl(path, path, (char*)NULL);
    return -1;
#endif
}

MULK_OS_UNUSED static inline int64_t mulk_os_exit_code(int64_t code) {
    exit((int)code);
    return code;
}

enum { MULK_OS_STDIN_SLOTS = 16 };
MULK_OS_UNUSED static MULK_OS_TLS char* mulk_os_stdin_bufs[MULK_OS_STDIN_SLOTS] = {0};
MULK_OS_UNUSED static MULK_OS_TLS size_t mulk_os_stdin_caps[MULK_OS_STDIN_SLOTS] = {0};
MULK_OS_UNUSED static MULK_OS_TLS size_t mulk_os_stdin_idx = 0u;

MULK_OS_UNUSED static inline const char* mulk_os_read_line_stdin(void) {
    size_t slot = mulk_os_stdin_idx;
    mulk_os_stdin_idx = (slot + 1u) % (size_t)MULK_OS_STDIN_SLOTS;
    size_t cap = mulk_os_stdin_caps[slot] ? mulk_os_stdin_caps[slot] : 4096u;
    if (!mulk_os_stdin_bufs[slot]) {
        mulk_os_stdin_bufs[slot] = (char*)malloc(cap);
        if (!mulk_os_stdin_bufs[slot]) return "";
        mulk_os_stdin_caps[slot] = cap;
    }
    char* buf = mulk_os_stdin_bufs[slot];
    size_t len = 0;
    for (;;) {
        int ch = fgetc(stdin);
        if (ch == EOF || ch == '\n') break;
        if (len + 2u >= mulk_os_stdin_caps[slot]) {
            size_t ncap = mulk_os_stdin_caps[slot] * 2u;
            if (ncap > ((size_t)16u << 20)) break;
            char* nb = (char*)realloc(buf, ncap);
            if (!nb) break;
            buf = nb;
            mulk_os_stdin_bufs[slot] = nb;
            mulk_os_stdin_caps[slot] = ncap;
        }
        buf[len++] = (char)ch;
    }
    if (len > 0u && buf[len - 1u] == '\r') len--;
    buf[len] = '\0';
    return buf;
}

#endif
