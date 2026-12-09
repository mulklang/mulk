// std/robot/supervisor_rt.h
// OS-isolated POSIX fork/waitpid process restart supervision tree
#ifndef MULK_SUPERVISOR_RT_H
#define MULK_SUPERVISOR_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <stdint.h>
#if defined(_WIN32)
#include "std/core/win_posix_compat.h"
#else
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_SUP_UNUSED __attribute__((unused))
#else
#define MULK_SUP_UNUSED
#endif

/* Runs a bounded isolated worker child probe and returns number of clean restarts executed */
MULK_SUP_UNUSED static inline int64_t mulk_sup_run_isolated(int64_t fail_first_n, int64_t max_restarts) {
#if defined(_WIN32)
    (void)fail_first_n;
    (void)max_restarts;
    return -1;
#else
    if (max_restarts < 0) return -1;
    int64_t attempts = 0;
    while (attempts <= max_restarts) {
        pid_t pid = fork();
        if (pid < 0) {
            return -1;
        }
        if (pid == 0) {
            if (attempts < fail_first_n) {
                _exit(1);
            }
            _exit(0);
        }
        int status = 0;
        if (waitpid(pid, &status, 0) < 0) {
            return -1;
        }
        if (WIFEXITED(status) && WEXITSTATUS(status) == 0) {
            return attempts;
        }
        attempts += 1;
    }
    return -2; /* Max restarts exceeded -> escalate fault */
#endif
}

#endif
