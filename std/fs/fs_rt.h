// std/fs/fs_rt.h
// Zero-heap bounded filesystem primitives with rotating read slots (`allow: [fs]`)
#ifndef MULK_FS_RT_H
#define MULK_FS_RT_H

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_FS_UNUSED __attribute__((unused))
#else
#define MULK_FS_UNUSED
#endif

enum { MULK_FS_READ_BUF_CAP = 65536, MULK_FS_SLOTS = 4 };
static char mulk_fs_read_slots[MULK_FS_SLOTS][MULK_FS_READ_BUF_CAP];
static size_t mulk_fs_slot_idx = 0;

MULK_FS_UNUSED static inline bool mulk_fs_exists(const char* path) {
    if (!path || !*path) return false;
    FILE* f = fopen(path, "rb");
    if (!f) return false;
    fclose(f);
    return true;
}

MULK_FS_UNUSED static inline int64_t mulk_fs_size(const char* path) {
    if (!path || !*path) return -1;
    FILE* f = fopen(path, "rb");
    if (!f) return -1;
    if (fseek(f, 0, SEEK_END) != 0) {
        fclose(f);
        return -1;
    }
    long sz = ftell(f);
    fclose(f);
    return (sz >= 0) ? (int64_t)sz : -1;
}

MULK_FS_UNUSED static inline const char* mulk_fs_read_str(const char* path) {
    char* buf = mulk_fs_read_slots[mulk_fs_slot_idx];
    mulk_fs_slot_idx = (mulk_fs_slot_idx + 1u) % MULK_FS_SLOTS;
    buf[0] = '\0';
    if (!path || !*path) return buf;
    FILE* f = fopen(path, "rb");
    if (!f) return buf;
    size_t n = fread(buf, 1, MULK_FS_READ_BUF_CAP - 1u, f);
    fclose(f);
    buf[n] = '\0';
    return buf;
}

MULK_FS_UNUSED static inline int64_t mulk_fs_write_mode(const char* path, const char* content, const char* mode) {
    if (!path || !*path || !content) return -1;
    FILE* f = fopen(path, mode);
    if (!f) return -1;
    size_t len = strlen(content);
    size_t wrote = fwrite(content, 1, len, f);
    fclose(f);
    return (wrote == len) ? (int64_t)wrote : -1;
}

MULK_FS_UNUSED static inline int64_t mulk_fs_write_str(const char* path, const char* content) {
    return mulk_fs_write_mode(path, content, "wb");
}

MULK_FS_UNUSED static inline int64_t mulk_fs_append_str(const char* path, const char* content) {
    return mulk_fs_write_mode(path, content, "ab");
}

MULK_FS_UNUSED static inline bool mulk_fs_delete(const char* path) {
    if (!path || !*path) return false;
    return remove(path) == 0;
}

#endif // MULK_FS_RT_H
