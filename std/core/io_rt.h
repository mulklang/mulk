// std/core/io_rt.h
// Zero-heap 1 MiB / 2 MiB static buffers & Stage-2 hosted token storage
#ifndef MULK_IO_RT_H
#define MULK_IO_RT_H

#include <ctype.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { MULK_STATIC_SRC_CAP = 1048576, MULK_STATIC_OUT_CAP = 2097152 };

static uint8_t mulk_static_src_buf[MULK_STATIC_SRC_CAP];
static uint64_t mulk_static_src_len = 0;

static uint8_t mulk_static_out_buf[MULK_STATIC_OUT_CAP];
static uint64_t mulk_static_out_len = 0;

static inline int64_t mulk_io_load_source(const char* path) {
    FILE* f = fopen(path, "rb");
    if (!f) {
        mulk_static_src_len = 0;
        return 0;
    }
    size_t n = fread(mulk_static_src_buf, 1, MULK_STATIC_SRC_CAP, f);
    fclose(f);
    mulk_static_src_len = (uint64_t)n;
    return (int64_t)mulk_static_src_len;
}

static inline int64_t mulk_io_load_source_env(const char* fallback_path) {
    const char* env_path = getenv("MULK_STAGE1_IN");
    if (env_path && *env_path) {
        return mulk_io_load_source(env_path);
    }
    return mulk_io_load_source(fallback_path);
}

static inline uint8_t mulk_io_source_byte(int64_t idx) {
    if (idx < 0 || (uint64_t)idx >= mulk_static_src_len) return 0;
    return mulk_static_src_buf[(uint64_t)idx];
}

static inline void mulk_io_out_reset(void) {
    mulk_static_out_len = 0;
}

static inline void mulk_io_out_byte(uint8_t b) {
    if (mulk_static_out_len < MULK_STATIC_OUT_CAP) {
        mulk_static_out_buf[mulk_static_out_len++] = b;
    }
}

static inline void mulk_io_out_cstr(const char* s) {
    for (const char* p = s; p && *p; ++p) {
        mulk_io_out_byte((uint8_t)(*p));
    }
}

static inline int64_t mulk_io_out_flush_env_name(const char* env_var) {
    const char* out_path = getenv(env_var);
    if (!out_path || !*out_path) return 0;
    FILE* f = fopen(out_path, "wb");
    if (!f) return -1;
    fwrite(mulk_static_out_buf, 1, (size_t)mulk_static_out_len, f);
    fclose(f);
    return 1;
}

static inline int64_t mulk_io_out_flush_env(void) {
    return mulk_io_out_flush_env_name("MULK_STAGE1_OUT");
}

static inline int64_t mulk_io_out_flush_toks(void) {
    return mulk_io_out_flush_env_name("MULK_STAGE1_TOKS");
}

static inline bool mulk_io_wants_toks(void) {
    const char* p = getenv("MULK_STAGE1_TOKS");
    return p != NULL && *p != '\0';
}

static inline int64_t mulk_io_out_flush_ast(void) {
    return mulk_io_out_flush_env_name("MULK_STAGE1_AST");
}

static inline bool mulk_io_wants_ast(void) {
    const char* p = getenv("MULK_STAGE1_AST");
    return p != NULL && *p != '\0';
}

typedef struct {
    uint32_t off;
    uint32_t len;
    uint32_t line;
    uint32_t col;
    uint8_t tag;
} MulkS2Tok;

#ifdef MULK_NO_HEAP
enum { MULK_S2_MAX_TOKS = 65536 };
static MulkS2Tok mulk_s2_toks[MULK_S2_MAX_TOKS];
static int64_t mulk_s2_tok_len = 0;

static inline void mulk_io_tok2_clear(void) {
    mulk_s2_tok_len = 0;
}

static inline void mulk_io_tok2_push(uint8_t tag, int64_t off, int64_t line, int64_t col, int64_t len) {
    if (mulk_s2_tok_len < MULK_S2_MAX_TOKS) {
        MulkS2Tok* t = &mulk_s2_toks[mulk_s2_tok_len++];
        t->off = (uint32_t)off;
        t->len = (uint32_t)len;
        t->line = (uint32_t)line;
        t->col = (uint32_t)col;
        t->tag = tag;
    }
}
#else
static MulkS2Tok* mulk_s2_toks = NULL;
static int64_t mulk_s2_tok_len = 0;
static int64_t mulk_s2_tok_cap = 0;

static inline void mulk_io_tok2_clear(void) {
    mulk_s2_tok_len = 0;
}

static inline void mulk_io_tok2_push(uint8_t tag, int64_t off, int64_t line, int64_t col, int64_t len) {
    if (mulk_s2_tok_len >= mulk_s2_tok_cap) {
        int64_t next_cap = mulk_s2_tok_cap > 0 ? mulk_s2_tok_cap * 2 : 16384;
        MulkS2Tok* grown = (MulkS2Tok*)realloc(mulk_s2_toks, (size_t)next_cap * sizeof(MulkS2Tok));
        if (!grown) return;
        mulk_s2_toks = grown;
        mulk_s2_tok_cap = next_cap;
    }
    MulkS2Tok* t = &mulk_s2_toks[mulk_s2_tok_len++];
    t->off = (uint32_t)off;
    t->len = (uint32_t)len;
    t->line = (uint32_t)line;
    t->col = (uint32_t)col;
    t->tag = tag;
}
#endif

static inline int64_t mulk_io_tok2_len(void) {
    return mulk_s2_tok_len;
}

static inline uint8_t mulk_io_tok2_tag(int64_t i) {
    if (i < 0 || i >= mulk_s2_tok_len) return 0u;
    return mulk_s2_toks[i].tag;
}

static inline int64_t mulk_io_tok2_off(int64_t i) {
    if (i < 0 || i >= mulk_s2_tok_len) return 0;
    return (int64_t)mulk_s2_toks[i].off;
}

static inline int64_t mulk_io_tok2_text_len(int64_t i) {
    if (i < 0 || i >= mulk_s2_tok_len) return 0;
    return (int64_t)mulk_s2_toks[i].len;
}

static inline int64_t mulk_io_tok2_line(int64_t i) {
    if (i < 0 || i >= mulk_s2_tok_len) return 1;
    return (int64_t)mulk_s2_toks[i].line;
}

static inline int64_t mulk_io_tok2_col(int64_t i) {
    if (i < 0 || i >= mulk_s2_tok_len) return 1;
    return (int64_t)mulk_s2_toks[i].col;
}

static inline bool mulk_io_tok2_eq(int64_t i, const char* s) {
    if (i < 0 || i >= mulk_s2_tok_len || !s) return false;
    size_t sl = strlen(s);
    MulkS2Tok* t = &mulk_s2_toks[i];
    if ((size_t)t->len != sl) return false;
    return memcmp(mulk_static_src_buf + t->off, s, sl) == 0;
}

static inline void mulk_io_fail_exit(int64_t code) {
    exit((int)code);
}

static inline int64_t mulk_f64_to_bits(double v) {
    uint64_t bits = 0u;
    memcpy(&bits, &v, sizeof(bits));
    return (int64_t)bits;
}

static inline bool mulk_io_is_diag_json(void) {
    const char* d = getenv("MULK_STAGE1_DIAG");
    if (!d) return false;
    return d[0] == 'j' && d[1] == 's' && d[2] == 'o' && d[3] == 'n' && d[4] == '\0';
}

static inline int64_t mulk_io_eprintln(const char* s) {
    if (s) {
        fprintf(stderr, "%s\n", s);
        fflush(stderr);
    }
    return 0;
}

#endif // MULK_IO_RT_H
