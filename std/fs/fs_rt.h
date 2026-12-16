// std/fs/fs_rt.h
// Zero-heap bounded filesystem primitives with rotating read slots (`allow: [fs]`)
#ifndef MULK_FS_RT_H
#define MULK_FS_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#include <direct.h>
#else
#include <dirent.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_FS_UNUSED __attribute__((unused))
#else
#define MULK_FS_UNUSED
#endif

enum { MULK_FS_READ_BUF_CAP = 65536, MULK_FS_SLOTS = 4 };
static char mulk_fs_read_slots[MULK_FS_SLOTS][MULK_FS_READ_BUF_CAP];
static size_t mulk_fs_slot_idx = 0;

MULK_FS_UNUSED static inline bool mulk_fs_is_dir(const char* path) {
    if (!path || !*path) return false;
#if defined(_WIN32)
    DWORD attr = GetFileAttributesA(path);
    return (attr != INVALID_FILE_ATTRIBUTES) && ((attr & FILE_ATTRIBUTE_DIRECTORY) != 0);
#else
    struct stat st;
    if (stat(path, &st) != 0) return false;
    return S_ISDIR(st.st_mode);
#endif
}

MULK_FS_UNUSED static inline const char* mulk_fs_read_chunk(const char* path, int64_t offset) {
    char* buf = mulk_fs_read_slots[mulk_fs_slot_idx];
    mulk_fs_slot_idx = (mulk_fs_slot_idx + 1u) % MULK_FS_SLOTS;
    buf[0] = '\0';
    if (!path || !*path || offset < 0) return buf;
#if defined(_WIN32)
    FILE* f = fopen(path, "rb");
    if (!f) return buf;
    if (_fseeki64(f, offset, SEEK_SET) != 0) {
        fclose(f);
        return buf;
    }
    size_t n = fread(buf, 1, MULK_FS_READ_BUF_CAP - 1u, f);
    fclose(f);
    buf[n] = '\0';
    return buf;
#else
    int fd = open(path, O_RDONLY);
    if (fd < 0) return buf;
    if (offset > 0 && lseek(fd, (off_t)offset, SEEK_SET) == (off_t)-1) {
        close(fd);
        return buf;
    }
    size_t total = 0u;
    while (total < MULK_FS_READ_BUF_CAP - 1u) {
        ssize_t n = read(fd, buf + total, (MULK_FS_READ_BUF_CAP - 1u) - total);
        if (n > 0) {
            total += (size_t)n;
        } else if (n == 0) {
            break;
        } else if (errno != EINTR) {
            break;
        }
    }
    close(fd);
    buf[total] = '\0';
    return buf;
#endif
}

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
#if defined(_WIN32)
    FILE* f = fopen(path, "rb");
    if (!f) return buf;
    size_t n = fread(buf, 1, MULK_FS_READ_BUF_CAP - 1u, f);
    fclose(f);
    buf[n] = '\0';
    return buf;
#else
    int fd = open(path, O_RDONLY);
    if (fd < 0) return buf;
    size_t total = 0u;
    while (total < MULK_FS_READ_BUF_CAP - 1u) {
        ssize_t n = read(fd, buf + total, (MULK_FS_READ_BUF_CAP - 1u) - total);
        if (n > 0) {
            total += (size_t)n;
        } else if (n == 0) {
            break;
        } else if (errno != EINTR) {
            break;
        }
    }
    close(fd);
    buf[total] = '\0';
    return buf;
#endif
}

MULK_FS_UNUSED static inline int64_t mulk_fs_write_mode(const char* path, const char* content, const char* mode) {
    if (!path || !*path || !content) return -1;
#if defined(_WIN32)
    FILE* f = fopen(path, mode);
    if (!f) return -1;
    size_t len = strlen(content);
    size_t wrote = fwrite(content, 1, len, f);
    fclose(f);
    return (wrote == len) ? (int64_t)wrote : -1;
#else
    int flags = O_WRONLY | O_CREAT | ((mode && mode[0] == 'a') ? O_APPEND : O_TRUNC);
    int fd = open(path, flags, 0644);
    if (fd < 0) return -1;
    size_t len = strlen(content);
    size_t off = 0u;
    while (off < len) {
        ssize_t w = write(fd, content + off, len - off);
        if (w > 0) {
            off += (size_t)w;
        } else if (errno != EINTR) {
            close(fd);
            return -1;
        }
    }
    close(fd);
    return (int64_t)len;
#endif
}

MULK_FS_UNUSED static inline int64_t mulk_fs_write_str(const char* path, const char* content) {
    return mulk_fs_write_mode(path, content, "wb");
}

MULK_FS_UNUSED static inline int64_t mulk_fs_append_str(const char* path, const char* content) {
    return mulk_fs_write_mode(path, content, "ab");
}

MULK_FS_UNUSED static inline int64_t mulk_fs_write_hex_bytes(const char* path, const char* hex) {
    if (!path || !*path || !hex) return -1;
    FILE* f = fopen(path, "wb");
    if (!f) return -1;
    size_t written = 0u;
    uint8_t buf[1024];
    size_t bi = 0u;
    for (const char* p = hex; p[0] && p[1]; p += 2) {
        char c0 = p[0], c1 = p[1];
        int hi = (c0 >= '0' && c0 <= '9') ? (c0 - '0')
               : (c0 >= 'a' && c0 <= 'f') ? (c0 - 'a' + 10)
               : (c0 >= 'A' && c0 <= 'F') ? (c0 - 'A' + 10) : -1;
        int lo = (c1 >= '0' && c1 <= '9') ? (c1 - '0')
               : (c1 >= 'a' && c1 <= 'f') ? (c1 - 'a' + 10)
               : (c1 >= 'A' && c1 <= 'F') ? (c1 - 'A' + 10) : -1;
        if (hi < 0 || lo < 0) {
            fclose(f);
            return -1;
        }
        buf[bi++] = (uint8_t)((hi << 4) | lo);
        if (bi == sizeof(buf)) {
            if (fwrite(buf, 1u, bi, f) != bi) { fclose(f); return -1; }
            written += bi;
            bi = 0u;
        }
    }
    if (bi > 0u) {
        if (fwrite(buf, 1u, bi, f) != bi) { fclose(f); return -1; }
        written += bi;
    }
    fclose(f);
    return (int64_t)written;
}

MULK_FS_UNUSED static inline bool mulk_fs_delete(const char* path) {
    if (!path || !*path) return false;
    return remove(path) == 0;
}

MULK_FS_UNUSED static inline int64_t mulk_fs_mkdir_all(const char* path) {
    if (!path || !path[0]) return -1;
    char tmp[1024];
    size_t len = strlen(path);
    if (len >= sizeof(tmp)) return -1;
    memcpy(tmp, path, len + 1u);
    while (len > 1u && (tmp[len - 1u] == '/' || tmp[len - 1u] == '\\')) tmp[--len] = '\0';
    for (size_t i = 1u; i < len; ++i) {
        if (tmp[i] == '/' || tmp[i] == '\\') {
#if defined(_WIN32)
            if (i == 2u && tmp[1] == ':') continue;
            char saved = tmp[i];
            tmp[i] = '\0';
            if (_mkdir(tmp) != 0 && errno != EEXIST) return -1;
            tmp[i] = saved;
#else
            tmp[i] = '\0';
            if (mkdir(tmp, 0755) != 0 && errno != EEXIST) return -1;
            tmp[i] = '/';
#endif
        }
    }
#if defined(_WIN32)
    if (_mkdir(tmp) != 0 && errno != EEXIST) return -1;
#else
    if (mkdir(tmp, 0755) != 0 && errno != EEXIST) return -1;
#endif
    return 0;
}

MULK_FS_UNUSED static inline int64_t mulk_fs_rename(const char* src, const char* dst) {
    if (!src || !src[0] || !dst || !dst[0]) return -1;
    return rename(src, dst) == 0 ? 0 : -1;
}

MULK_FS_UNUSED static inline const char* mulk_fs_list_dir(const char* path) {
    char* buf = mulk_fs_read_slots[mulk_fs_slot_idx];
    mulk_fs_slot_idx = (mulk_fs_slot_idx + 1u) % MULK_FS_SLOTS;
    buf[0] = '\0';
    if (!path || !path[0]) return buf;
    size_t pos = 0u;
#if defined(_WIN32)
    char pattern[1024];
    int pn = snprintf(pattern, sizeof(pattern), "%s\\*", path);
    if (pn <= 0 || (size_t)pn >= sizeof(pattern)) return buf;
    WIN32_FIND_DATAA fd;
    HANDLE h = FindFirstFileA(pattern, &fd);
    if (h == INVALID_HANDLE_VALUE) return buf;
    do {
        if (strcmp(fd.cFileName, ".") == 0 || strcmp(fd.cFileName, "..") == 0) continue;
        int n = snprintf(buf + pos, MULK_FS_READ_BUF_CAP - pos, "%s%s", pos > 0u ? "\n" : "", fd.cFileName);
        if (n <= 0 || pos + (size_t)n >= MULK_FS_READ_BUF_CAP - 1u) break;
        pos += (size_t)n;
    } while (FindNextFileA(h, &fd));
    FindClose(h);
#else
    DIR* d = opendir(path);
    if (!d) return buf;
    struct dirent* ent;
    while ((ent = readdir(d)) != NULL) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0) continue;
        int n = snprintf(buf + pos, MULK_FS_READ_BUF_CAP - pos, "%s%s", pos > 0u ? "\n" : "", ent->d_name);
        if (n <= 0 || pos + (size_t)n >= MULK_FS_READ_BUF_CAP - 1u) break;
        pos += (size_t)n;
    }
    closedir(d);
#endif
    return buf;
}

#endif // MULK_FS_RT_H
