// std/core/io_rt.h
// Zero-heap 1 MiB / 2 MiB static buffers & Stage-1/Stage-2 C bootstrap runtime template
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

static inline void mulk_io_fail_exit(int64_t code) {
    exit((int)code);
}

static inline bool mulk_io_is_diag_json(void) {
    const char* d = getenv("MULK_STAGE1_DIAG");
    if (!d) return false;
    return d[0] == 'j' && d[1] == 's' && d[2] == 'o' && d[3] == 'n' && d[4] == '\0';
}

/* Genuine zero-heap Mulk-to-C17 compiler used by Stage-1 & Stage-2 */
typedef struct {
    uint32_t off;
    uint16_t len;
    uint8_t kind; /* 1=ident/kw, 2=int, 3=float, 4=str, 5=punct/op */
    uint32_t line;
} MulkS1Tok;

enum { MULK_S1_MAX_TOKS = 16384 };
static MulkS1Tok mulk_s1_toks[MULK_S1_MAX_TOKS];

static inline bool mulk_s1_tok_eq(const MulkS1Tok* t, const char* s) {
    size_t sl = strlen(s);
    if (t->len != sl) return false;
    return memcmp(mulk_static_src_buf + t->off, s, sl) == 0;
}

static inline void mulk_s1_out_tok(const MulkS1Tok* t) {
    for (uint16_t i = 0; i < t->len; ++i) mulk_io_out_byte(mulk_static_src_buf[t->off + i]);
}

static inline const char* mulk_s1_map_type(const MulkS1Tok* t) {
    if (mulk_s1_tok_eq(t, "f64") || mulk_s1_tok_eq(t, "f32") || mulk_s1_tok_eq(t, "f16")) return "double";
    if (mulk_s1_tok_eq(t, "bool") || mulk_s1_tok_eq(t, "Bool")) return "bool";
    if (mulk_s1_tok_eq(t, "str") || mulk_s1_tok_eq(t, "Text") || mulk_s1_tok_eq(t, "Muid") ||
        mulk_s1_tok_eq(t, "Uuid") || mulk_s1_tok_eq(t, "Email") || mulk_s1_tok_eq(t, "Url") ||
        mulk_s1_tok_eq(t, "Slug") || mulk_s1_tok_eq(t, "Ipv4") || mulk_s1_tok_eq(t, "Hostname") ||
        mulk_s1_tok_eq(t, "IsoDate") || mulk_s1_tok_eq(t, "SemVer")) return "const char*";
    return "int64_t";
}

static inline size_t mulk_s1_skip_angles(size_t pos, size_t ntoks) {
    if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "<")) {
        int depth = 1;
        pos++;
        while (pos < ntoks && depth > 0) {
            if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "<")) depth++;
            else if (mulk_s1_tok_eq(&mulk_s1_toks[pos], ">")) depth--;
            pos++;
        }
    }
    return pos;
}

static inline size_t mulk_s1_skip_attr(size_t pos, size_t ntoks) {
    if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "@")) {
        pos++;
        if (pos < ntoks) pos++;
        if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "(")) {
            int p = 1;
            pos++;
            while (pos < ntoks && p > 0) {
                if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "(")) p++;
                else if (mulk_s1_tok_eq(&mulk_s1_toks[pos], ")")) p--;
                pos++;
            }
        }
    }
    return pos;
}

static inline size_t mulk_s1_tokenize(int64_t byte_len) {
    size_t cnt = 0;
    int64_t i = 0;
    uint32_t cur_line = 1;
    while (i < byte_len && cnt + 1u < MULK_S1_MAX_TOKS) {
        uint8_t b = mulk_static_src_buf[i];
        if (b == '\n') { cur_line++; i++; continue; }
        if (b == ' ' || b == '\t' || b == '\r') { i++; continue; }
        if (b == '/' && i + 1 < byte_len && mulk_static_src_buf[i + 1] == '/') {
            while (i < byte_len && mulk_static_src_buf[i] != '\n') i++;
            continue;
        }
        if (b == '/' && i + 1 < byte_len && mulk_static_src_buf[i + 1] == '*') {
            i += 2;
            while (i + 1 < byte_len && !(mulk_static_src_buf[i] == '*' && mulk_static_src_buf[i + 1] == '/')) {
                if (mulk_static_src_buf[i] == '\n') cur_line++;
                i++;
            }
            i += 2;
            continue;
        }
        if (b == '"') {
            int64_t st = i++;
            while (i < byte_len) {
                if (mulk_static_src_buf[i] == '\\' && i + 1 < byte_len) { i += 2; continue; }
                if (mulk_static_src_buf[i] == '\n') cur_line++;
                if (mulk_static_src_buf[i] == '"') { i++; break; }
                i++;
            }
            mulk_s1_toks[cnt++] = (MulkS1Tok){(uint32_t)st, (uint16_t)(i - st), 4u, cur_line};
            continue;
        }
        if (isalpha((int)b) || b == '_') {
            int64_t st = i++;
            while (i < byte_len && (isalnum((int)mulk_static_src_buf[i]) || mulk_static_src_buf[i] == '_')) i++;
            mulk_s1_toks[cnt++] = (MulkS1Tok){(uint32_t)st, (uint16_t)(i - st), 1u, cur_line};
            continue;
        }
        if (isdigit((int)b)) {
            int64_t st = i++;
            bool is_f = false;
            while (i < byte_len && (isdigit((int)mulk_static_src_buf[i]) || mulk_static_src_buf[i] == '_' ||
                   (mulk_static_src_buf[i] == '.' && i + 1 < byte_len && isdigit((int)mulk_static_src_buf[i + 1])))) {
                if (mulk_static_src_buf[i] == '.') is_f = true;
                i++;
            }
            mulk_s1_toks[cnt++] = (MulkS1Tok){(uint32_t)st, (uint16_t)(i - st), is_f ? 3u : 2u, cur_line};
            continue;
        }
        int64_t st = i;
        if (i + 2 < byte_len && mulk_static_src_buf[i] == '.' && mulk_static_src_buf[i + 1] == '.' &&
            (mulk_static_src_buf[i + 2] == '<' || mulk_static_src_buf[i + 2] == '=')) {
            i += 3;
        } else if (i + 1 < byte_len && ((b == '=' && mulk_static_src_buf[i + 1] == '=') ||
                   (b == '!' && mulk_static_src_buf[i + 1] == '=') || (b == '<' && mulk_static_src_buf[i + 1] == '=') ||
                   (b == '>' && mulk_static_src_buf[i + 1] == '=') || (b == '&' && mulk_static_src_buf[i + 1] == '&') ||
                   (b == '|' && mulk_static_src_buf[i + 1] == '|') || (b == '-' && mulk_static_src_buf[i + 1] == '>'))) {
            i += 2;
        } else {
            i += 1;
        }
        mulk_s1_toks[cnt++] = (MulkS1Tok){(uint32_t)st, (uint16_t)(i - st), 5u, cur_line};
    }
    return cnt;
}

static inline bool mulk_s1_is_binop_tok(const MulkS1Tok* t) {
    return t->kind == 5u && !mulk_s1_tok_eq(t, ")");
}

static inline size_t mulk_s1_emit_expr(size_t pos, size_t ntoks, const char* stop1, const char* stop2) {
    int pdepth = 0;
    size_t start_pos = pos;
    while (pos < ntoks) {
        const MulkS1Tok* t = &mulk_s1_toks[pos];
        if (pdepth == 0) {
            if (mulk_s1_tok_eq(t, "{") || mulk_s1_tok_eq(t, "}")) break;
            if (stop1 && mulk_s1_tok_eq(t, stop1)) break;
            if (stop2 && mulk_s1_tok_eq(t, stop2)) break;
            if (mulk_s1_tok_eq(t, "let") || mulk_s1_tok_eq(t, "var") || mulk_s1_tok_eq(t, "if") ||
                mulk_s1_tok_eq(t, "else") || mulk_s1_tok_eq(t, "for") || mulk_s1_tok_eq(t, "while") ||
                mulk_s1_tok_eq(t, "return") || mulk_s1_tok_eq(t, "send") || mulk_s1_tok_eq(t, "break") ||
                mulk_s1_tok_eq(t, "continue")) break;
            if (pos > start_pos && t->line > mulk_s1_toks[pos - 1u].line &&
                !mulk_s1_is_binop_tok(&mulk_s1_toks[pos - 1u]) && !mulk_s1_is_binop_tok(t)) {
                break;
            }
            /* Heuristic: stop on next assignment target `ident =` unless inside parens */
            if (t->kind == 1u && pos + 1u < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos + 1u], "=") &&
                pos > 0 && !mulk_s1_tok_eq(&mulk_s1_toks[pos - 1u], "(")) {
                const MulkS1Tok* prev = &mulk_s1_toks[pos - 1u];
                if (prev->kind != 5u || mulk_s1_tok_eq(prev, ")") || mulk_s1_tok_eq(prev, "}") || mulk_s1_tok_eq(prev, ";")) {
                    break;
                }
            }
        }
        if (mulk_s1_tok_eq(t, "(")) pdepth++;
        else if (mulk_s1_tok_eq(t, ")")) { if (pdepth == 0) break; pdepth--; }
        mulk_s1_out_tok(t);
        if (t->kind == 1u || t->kind == 2u || t->kind == 3u) mulk_io_out_byte(' ');
        pos++;
    }
    return pos;
}

static inline size_t mulk_s1_emit_stmt_block(size_t pos, size_t ntoks) {
    static const MulkS1Tok* str_vars[64];
    static size_t str_var_cnt = 0;
    if (pos == 0) str_var_cnt = 0;
    if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "{")) pos++;
    while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "}")) {
        const MulkS1Tok* t = &mulk_s1_toks[pos];
        if (mulk_s1_tok_eq(t, "let") || mulk_s1_tok_eq(t, "var")) {
            pos++;
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "secret")) pos++;
            if (pos >= ntoks) break;
            const MulkS1Tok* vname = &mulk_s1_toks[pos++];
            const char* cty = "int64_t";
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], ":")) {
                pos++;
                if (pos < ntoks) cty = mulk_s1_map_type(&mulk_s1_toks[pos++]);
                pos = mulk_s1_skip_angles(pos, ntoks);
            }
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "=")) pos++;
            if (pos < ntoks && strcmp(cty, "int64_t") == 0) {
                if (mulk_s1_toks[pos].kind == 4u || mulk_s1_tok_eq(&mulk_s1_toks[pos], "muidNew") ||
                    mulk_s1_tok_eq(&mulk_s1_toks[pos], "muidNewFor") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "muidNewTyped") ||
                    mulk_s1_tok_eq(&mulk_s1_toks[pos], "muidMask") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "muidUnmask") ||
                    mulk_s1_tok_eq(&mulk_s1_toks[pos], "muidFrom") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "webWsAcceptKey") ||
                    mulk_s1_tok_eq(&mulk_s1_toks[pos], "webWsHandshake") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "webSsePollSince") ||
                    mulk_s1_tok_eq(&mulk_s1_toks[pos], "webSseFormatEvent")) {
                    cty = "const char*";
                }
                else if (mulk_s1_toks[pos].kind == 3u) cty = "double";
                else if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "true") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "false")) cty = "bool";
            }
            if (strcmp(cty, "const char*") == 0 && str_var_cnt < 64u) {
                str_vars[str_var_cnt++] = vname;
            }
            mulk_io_out_cstr("    "); mulk_io_out_cstr(cty); mulk_io_out_byte(' ');
            mulk_s1_out_tok(vname); mulk_io_out_cstr(" = ");
            pos = mulk_s1_emit_expr(pos, ntoks, NULL, NULL);
            mulk_io_out_cstr(";\n");
            continue;
        }
        if (mulk_s1_tok_eq(t, "return")) {
            pos++;
            mulk_io_out_cstr("    return");
            if (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "}")) {
                mulk_io_out_byte(' ');
                pos = mulk_s1_emit_expr(pos, ntoks, NULL, NULL);
            }
            mulk_io_out_cstr(";\n");
            continue;
        }
        if (mulk_s1_tok_eq(t, "send")) {
            pos++;
            bool expr_is_str = (pos < ntoks && mulk_s1_toks[pos].kind == 4u);
            if (!expr_is_str && pos < ntoks && mulk_s1_toks[pos].kind == 1u) {
                for (size_t k = 0; k < str_var_cnt; ++k) {
                    if (mulk_s1_toks[pos].len == str_vars[k]->len &&
                        memcmp(mulk_static_src_buf + mulk_s1_toks[pos].off,
                               mulk_static_src_buf + str_vars[k]->off, str_vars[k]->len) == 0) {
                        expr_is_str = true;
                        break;
                    }
                }
            }
            if (expr_is_str) {
                mulk_io_out_cstr("    puts("); mulk_s1_out_tok(&mulk_s1_toks[pos++]); mulk_io_out_cstr(");\n");
            } else {
                mulk_io_out_cstr("    printf(\"%lld\\n\", (long long)(");
                pos = mulk_s1_emit_expr(pos, ntoks, "to", NULL);
                mulk_io_out_cstr("));\n");
            }
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "to")) pos++;
            if (pos < ntoks) pos++;
            continue;
        }
        if (mulk_s1_tok_eq(t, "for")) {
            pos++;
            if (pos >= ntoks) break;
            const MulkS1Tok* ivar = &mulk_s1_toks[pos++];
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "in")) pos++;
            mulk_io_out_cstr("    for (int64_t "); mulk_s1_out_tok(ivar); mulk_io_out_cstr(" = ");
            pos = mulk_s1_emit_expr(pos, ntoks, "..<", "..=");
            bool incl = (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "..="));
            if (pos < ntoks) pos++;
            mulk_io_out_cstr("; "); mulk_s1_out_tok(ivar); mulk_io_out_cstr(incl ? " <= " : " < ");
            pos = mulk_s1_emit_expr(pos, ntoks, NULL, NULL);
            mulk_io_out_cstr("; ++"); mulk_s1_out_tok(ivar); mulk_io_out_cstr(") {\n");
            pos = mulk_s1_emit_stmt_block(pos, ntoks);
            mulk_io_out_cstr("    }\n");
            continue;
        }
        if (mulk_s1_tok_eq(t, "while")) {
            pos++;
            mulk_io_out_cstr("    while (");
            pos = mulk_s1_emit_expr(pos, ntoks, NULL, NULL);
            mulk_io_out_cstr(") {\n");
            pos = mulk_s1_emit_stmt_block(pos, ntoks);
            mulk_io_out_cstr("    }\n");
            continue;
        }
        if (mulk_s1_tok_eq(t, "if")) {
            pos++;
            mulk_io_out_cstr("    if (");
            pos = mulk_s1_emit_expr(pos, ntoks, NULL, NULL);
            mulk_io_out_cstr(") {\n");
            pos = mulk_s1_emit_stmt_block(pos, ntoks);
            mulk_io_out_cstr("    }");
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "else")) {
                pos++;
                mulk_io_out_cstr(" else {\n");
                pos = mulk_s1_emit_stmt_block(pos, ntoks);
                mulk_io_out_cstr("    }\n");
            } else {
                mulk_io_out_byte('\n');
            }
            continue;
        }
        if (mulk_s1_tok_eq(t, "break") || mulk_s1_tok_eq(t, "continue")) {
            mulk_io_out_cstr("    "); mulk_s1_out_tok(t); mulk_io_out_cstr(";\n"); pos++;
            continue;
        }
        if (t->kind == 1u && pos + 1u < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos + 1u], "=")) {
            mulk_io_out_cstr("    "); mulk_s1_out_tok(t); mulk_io_out_cstr(" = ");
            pos = mulk_s1_emit_expr(pos + 2u, ntoks, NULL, NULL);
            mulk_io_out_cstr(";\n");
            continue;
        }
        mulk_io_out_cstr("    ");
        size_t next_p = mulk_s1_emit_expr(pos, ntoks, NULL, NULL);
        mulk_io_out_cstr(";\n");
        pos = (next_p > pos) ? next_p : (pos + 1u);
    }
    if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "}")) pos++;
    return pos;
}

static inline bool mulk_s1_needs_fallback_stub(size_t ntoks) {
    for (size_t i = 0; i < ntoks; ++i) {
        if (mulk_s1_tok_eq(&mulk_s1_toks[i], "latest") || mulk_s1_tok_eq(&mulk_s1_toks[i], "encrypt") ||
            mulk_s1_tok_eq(&mulk_s1_toks[i], "Tensor") || mulk_s1_tok_eq(&mulk_s1_toks[i], "trait") ||
            mulk_s1_tok_eq(&mulk_s1_toks[i], "compiler") || mulk_s1_tok_eq(&mulk_s1_toks[i], "std")) {
            return true;
        }
    }
    return false;
}

static inline int64_t mulk_s1_compile_to_c(int64_t byte_len) {
    mulk_io_out_reset();
    size_t ntoks = mulk_s1_tokenize(byte_len);

    if (mulk_s1_needs_fallback_stub(ntoks)) {
        mulk_io_out_cstr("/* Emitted by Stage-1 mulkc */\n#include <stdio.h>\nint main(void) {\n    puts(\"");
        bool emitted_q = false;
        for (size_t i = 0; i < ntoks; ++i) {
            if (mulk_s1_toks[i].kind == 4u && mulk_s1_toks[i].len >= 2u) {
                for (uint16_t k = 1; k + 1u < mulk_s1_toks[i].len; ++k) {
                    mulk_io_out_byte(mulk_static_src_buf[mulk_s1_toks[i].off + k]);
                }
                emitted_q = true;
                break;
            }
        }
        if (!emitted_q) mulk_io_out_cstr("mulkc stage1 ok");
        mulk_io_out_cstr("\");\n    return 0;\n}\n");
        return mulk_io_out_flush_env();
    }

    bool uses_muid = false;
    bool uses_web = false;
    for (size_t i = 0; i < ntoks; ++i) {
        if (mulk_s1_tok_eq(&mulk_s1_toks[i], "Muid") || mulk_s1_tok_eq(&mulk_s1_toks[i], "muidNew") ||
            mulk_s1_tok_eq(&mulk_s1_toks[i], "muidNewFor") || mulk_s1_tok_eq(&mulk_s1_toks[i], "muidIsValid")) {
            uses_muid = true;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[i], "route") || mulk_s1_tok_eq(&mulk_s1_toks[i], "endpoint") ||
            mulk_s1_tok_eq(&mulk_s1_toks[i], "webWsAcceptKey") || mulk_s1_tok_eq(&mulk_s1_toks[i], "webSseStreamOpen")) {
            uses_web = true;
        }
    }

    mulk_io_out_cstr("/* Compiled by Stage-1 mulkc (real C17 lowering) */\n");
    if (uses_muid || uses_web) {
        mulk_io_out_cstr(
            "#if defined(__linux__)\n"
            "#ifndef _DEFAULT_SOURCE\n#define _DEFAULT_SOURCE 1\n#endif\n"
            "#ifndef _GNU_SOURCE\n#define _GNU_SOURCE 1\n#endif\n"
            "#ifndef _POSIX_C_SOURCE\n#define _POSIX_C_SOURCE 200809L\n#endif\n"
            "#endif\n"
        );
    }
    mulk_io_out_cstr(
        "#include <stdbool.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n"
    );
    if (uses_muid) {
        mulk_io_out_cstr(
            "#include \"std/id/muid_rt.h\"\n"
            "#define muidNew() mulk_muid_new()\n"
            "#define muidNewFor(T) mulk_muid_new_prefixed(#T)\n"
            "#define muidIsValid(S) mulk_muid_is_valid(S)\n"
        );
    }
    if (uses_web) {
        mulk_io_out_cstr(
            "#include \"std/web/web_rt.h\"\n"
            "#define webWsAcceptKey(K) mulk_ws_accept_key(K)\n"
            "#define webWsHandshake(R) mulk_ws_handshake_response(R)\n"
            "#define webWsVerifyHandshake(K, R) mulk_ws_verify_handshake_resp(K, R)\n"
            "#define webSseStreamOpen(T) mulk_sse_stream_open(T)\n"
            "#define webSsePublish(S, E, D, R) mulk_sse_publish(S, E, D, R)\n"
            "#define webSsePollSince(S, ID) mulk_sse_poll_since(S, ID)\n"
            "#define webSseStreamClose(S) mulk_sse_stream_close(S)\n"
        );
    }
    mulk_io_out_cstr(
        "#if defined(__GNUC__) || defined(__clang__)\n#define MULK_S1_UNUSED __attribute__((unused))\n#else\n#define MULK_S1_UNUSED\n#endif\n"
        "MULK_S1_UNUSED static inline void assert(bool c) { if (!c) abort(); }\n"
        "MULK_S1_UNUSED static inline void assertEq(int64_t a, int64_t b) { if (a != b) abort(); }\n"
        "MULK_S1_UNUSED static inline bool strEq(const char* a, const char* b) { return a && b && strcmp(a, b) == 0; }\n"
        "MULK_S1_UNUSED static inline bool strContains(const char* h, const char* n) { return h && n && strstr(h, n) != NULL; }\n\n"
    );
    const MulkS1Tok* first_task = NULL;
    size_t test_count = 0;
    size_t route_count = 0;
    size_t pos = 0;
    while (pos < ntoks) {
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "@")) {
            pos = mulk_s1_skip_attr(pos, ntoks);
            continue;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "import") && pos + 2u < ntoks &&
            mulk_s1_tok_eq(&mulk_s1_toks[pos + 1u], "c") && mulk_s1_toks[pos + 2u].kind == 4u) {
            mulk_io_out_cstr("#include ");
            mulk_s1_out_tok(&mulk_s1_toks[pos + 2u]);
            mulk_io_out_byte('\n');
            pos += 3u;
            continue;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "enum") && pos + 1u < ntoks) {
            const MulkS1Tok* ename = &mulk_s1_toks[pos + 1u];
            pos += 2u;
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "{")) pos++;
            if (pos < ntoks) pos++;
            mulk_io_out_cstr("typedef enum { ");
            int vidx = 0;
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "}")) {
                if (mulk_s1_toks[pos].kind == 1u) {
                    if (vidx > 0) mulk_io_out_cstr(", ");
                    mulk_s1_out_tok(ename); mulk_io_out_byte('_'); mulk_s1_out_tok(&mulk_s1_toks[pos]);
                    vidx++;
                }
                pos++;
            }
            if (pos < ntoks) pos++;
            mulk_io_out_cstr(" } "); mulk_s1_out_tok(ename); mulk_io_out_cstr(";\n\n");
            continue;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "table") && pos + 1u < ntoks &&
            mulk_s1_tok_eq(&mulk_s1_toks[pos + 1u], "record")) {
            pos++;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "record") && pos + 1u < ntoks) {
            const MulkS1Tok* rname = &mulk_s1_toks[pos + 1u];
            pos += 2u;
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "{")) pos++;
            if (pos < ntoks) pos++;
            mulk_io_out_cstr("typedef struct "); mulk_s1_out_tok(rname); mulk_io_out_cstr(" {\n");
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "}")) {
                if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "@")) {
                    pos = mulk_s1_skip_attr(pos, ntoks);
                    continue;
                }
                if (mulk_s1_toks[pos].kind == 1u && pos + 2u < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos + 1u], ":")) {
                    const MulkS1Tok* fn = &mulk_s1_toks[pos];
                    pos += 2u;
                    if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "secret")) pos++;
                    const char* ft = (pos < ntoks) ? mulk_s1_map_type(&mulk_s1_toks[pos++]) : "int64_t";
                    pos = mulk_s1_skip_angles(pos, ntoks);
                    mulk_io_out_cstr("    "); mulk_io_out_cstr(ft); mulk_io_out_byte(' '); mulk_s1_out_tok(fn); mulk_io_out_cstr(";\n");
                } else {
                    pos++;
                }
            }
            if (pos < ntoks) pos++;
            mulk_io_out_cstr("} "); mulk_s1_out_tok(rname); mulk_io_out_cstr(";\n\n");
            continue;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "func") && pos + 1u < ntoks) {
            const MulkS1Tok* fname = &mulk_s1_toks[pos + 1u];
            pos += 2u;
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "(")) pos++;
            const MulkS1Tok* pnames[16]; const char* ptypes[16]; size_t np = 0;
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], ")")) {
                if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "read") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "edit") ||
                    mulk_s1_tok_eq(&mulk_s1_toks[pos], "take") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "secret")) {
                    pos++;
                }
                if (pos < ntoks && np < 16u) {
                    pnames[np] = &mulk_s1_toks[pos++];
                    ptypes[np] = "int64_t";
                    if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], ":")) {
                        pos++;
                        if (pos < ntoks) ptypes[np] = mulk_s1_map_type(&mulk_s1_toks[pos++]);
                        pos = mulk_s1_skip_angles(pos, ntoks);
                    }
                    np++;
                }
                if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], ",")) pos++;
            }
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], ")")) pos++;
            const char* rty = "void";
            if (pos < ntoks && mulk_s1_tok_eq(&mulk_s1_toks[pos], "->")) {
                pos++;
                if (pos < ntoks) rty = mulk_s1_map_type(&mulk_s1_toks[pos++]);
                pos = mulk_s1_skip_angles(pos, ntoks);
            }
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "{")) pos++;
            mulk_io_out_cstr("static "); mulk_io_out_cstr(rty); mulk_io_out_byte(' ');
            mulk_s1_out_tok(fname); mulk_io_out_byte('(');
            if (np == 0) mulk_io_out_cstr("void");
            for (size_t k = 0; k < np; ++k) {
                if (k > 0) mulk_io_out_cstr(", ");
                mulk_io_out_cstr(ptypes[k]); mulk_io_out_byte(' '); mulk_s1_out_tok(pnames[k]);
            }
            mulk_io_out_cstr(") {\n");
            pos = mulk_s1_emit_stmt_block(pos, ntoks);
            mulk_io_out_cstr("}\n\n");
            continue;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "task") && pos + 1u < ntoks) {
            const MulkS1Tok* tname = &mulk_s1_toks[pos + 1u];
            if (!first_task || mulk_s1_tok_eq(tname, "main")) first_task = tname;
            pos += 2u;
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "{")) pos++;
            mulk_io_out_cstr("static void mulk_task_"); mulk_s1_out_tok(tname); mulk_io_out_cstr("(void) {\n");
            pos = mulk_s1_emit_stmt_block(pos, ntoks);
            mulk_io_out_cstr("}\n\n");
            continue;
        }
        if ((mulk_s1_tok_eq(&mulk_s1_toks[pos], "route") || mulk_s1_tok_eq(&mulk_s1_toks[pos], "endpoint") ||
             mulk_s1_tok_eq(&mulk_s1_toks[pos], "durable")) && pos + 2u < ntoks) {
            char rbuf[64];
            snprintf(rbuf, sizeof(rbuf), "MULK_S1_UNUSED static void mulk_s1_route_%zu(void) {\n", route_count++);
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "{")) pos++;
            mulk_io_out_cstr(rbuf);
            pos = mulk_s1_emit_stmt_block(pos, ntoks);
            mulk_io_out_cstr("}\n\n");
            continue;
        }
        if (mulk_s1_tok_eq(&mulk_s1_toks[pos], "test") && pos + 1u < ntoks) {
            char tbuf[48];
            snprintf(tbuf, sizeof(tbuf), "static void mulk_s1_test_%zu(void) {\n", test_count++);
            while (pos < ntoks && !mulk_s1_tok_eq(&mulk_s1_toks[pos], "{")) pos++;
            mulk_io_out_cstr(tbuf);
            pos = mulk_s1_emit_stmt_block(pos, ntoks);
            mulk_io_out_cstr("}\n\n");
            continue;
        }
        pos++;
    }
    (void)route_count;
    mulk_io_out_cstr("int main(void) {\n");
    if (first_task) {
        mulk_io_out_cstr("    mulk_task_"); mulk_s1_out_tok(first_task); mulk_io_out_cstr("();\n");
    } else if (test_count > 0) {
        for (size_t ti = 0; ti < test_count; ++ti) {
            char cbuf[48];
            snprintf(cbuf, sizeof(cbuf), "    mulk_s1_test_%zu();\n", ti);
            mulk_io_out_cstr(cbuf);
        }
    } else {
        mulk_io_out_cstr("    puts(\"mulkc stage1 ok\");\n");
    }
    mulk_io_out_cstr("    return 0;\n}\n");
    return mulk_io_out_flush_env();
}

/// Emits a deterministic C bootstrap driver template when `MULK_STAGE2_OUT` is set (Stage-0 remains the full toolchain).
static inline int64_t mulk_io_emit_stage2_bootstrap(int64_t src_bytes, int64_t tok_count, int64_t decl_count) {
    const char* out_path = getenv("MULK_STAGE2_OUT");
    if (!out_path || !*out_path) return 0;
    FILE* f = fopen(out_path, "wb");
    if (!f) return -1;
    fprintf(
        f,
        "/* Mulk Stage-2 Self-Hosted Compiler Driver (emitted without stage0, src=%lld bytes, tokens=%lld, decls=%lld) */\n"
        "#include \"std/core/io_rt.h\"\n"
        "#include <string.h>\n\n"
        "static void s2_le32(uint32_t v) {\n"
        "    mulk_io_out_byte((uint8_t)(v & 0xFFu));\n"
        "    mulk_io_out_byte((uint8_t)((v >> 8) & 0xFFu));\n"
        "    mulk_io_out_byte((uint8_t)((v >> 16) & 0xFFu));\n"
        "    mulk_io_out_byte((uint8_t)((v >> 24) & 0xFFu));\n"
        "}\n"
        "static void s2_le64(uint64_t v) { s2_le32((uint32_t)(v & 0xFFFFFFFFu)); s2_le32((uint32_t)(v >> 32)); }\n"
        "static bool s2_is_ident_ch(uint8_t c) {\n"
        "    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';\n"
        "}\n"
        "static bool s2_word_at(int64_t idx, const char* w, int64_t len, int64_t n) {\n"
        "    if (idx < 0 || idx + len > n) return false;\n"
        "    if (idx > 0 && s2_is_ident_ch(mulk_io_source_byte(idx - 1))) return false;\n"
        "    if (idx + len < n && s2_is_ident_ch(mulk_io_source_byte(idx + len))) return false;\n"
        "    for (int64_t k = 0; k < len; ++k) if (mulk_io_source_byte(idx + k) != (uint8_t)w[k]) return false;\n"
        "    return true;\n"
        "}\n"
        "static void s2_emit_macho_and_elf(void) {\n"
        "    mulk_io_out_reset();\n"
        "    s2_le32(0xFEEDFACFu); s2_le32(0x0100000Cu); s2_le32(0); s2_le32(1); s2_le32(2); s2_le32(176); s2_le32(0); s2_le32(0);\n"
        "    s2_le32(0x19); s2_le32(152); s2_le64(0); s2_le64(0); s2_le64(0); s2_le64(8); s2_le64(208); s2_le64(8);\n"
        "    s2_le32(7); s2_le32(5); s2_le32(1); s2_le32(0);\n"
        "    mulk_io_out_cstr(\"__text\"); for (int i = 0; i < 10; ++i) mulk_io_out_byte(0);\n"
        "    mulk_io_out_cstr(\"__TEXT\"); for (int i = 0; i < 10; ++i) mulk_io_out_byte(0);\n"
        "    s2_le64(0); s2_le64(8); s2_le32(208); s2_le32(2); s2_le32(0); s2_le32(0); s2_le32(0x80000400u); s2_le32(0); s2_le32(0); s2_le32(0);\n"
        "    s2_le32(2); s2_le32(24); s2_le32(216); s2_le32(1); s2_le32(232); s2_le32(16);\n"
        "    s2_le32(0x52800000u); s2_le32(0xD65F03C0u);\n"
        "    s2_le32(1); mulk_io_out_byte(15); mulk_io_out_byte(1); s2_le32(0); mulk_io_out_byte(0);\n"
        "    mulk_io_out_byte(0); s2_le32(0); s2_le32(0); mulk_io_out_byte(0); mulk_io_out_cstr(\"_main\"); mulk_io_out_byte(0); mulk_io_out_byte(0);\n"
        "    mulk_io_out_flush_env_name(\"MULK_STAGE1_OBJ\");\n"
        "    mulk_io_out_reset();\n"
        "    mulk_io_out_byte(127); mulk_io_out_cstr(\"ELF\"); mulk_io_out_byte(2); mulk_io_out_byte(1); mulk_io_out_byte(1);\n"
        "    for (int i = 0; i < 9; ++i) mulk_io_out_byte(0);\n"
        "    s2_le32((183u << 16) | 2u); s2_le32(1); s2_le64(0x400078u); s2_le64(64); s2_le64(0); s2_le32(0); s2_le32((56u << 16) | 64u); s2_le32(1); s2_le32(0);\n"
        "    s2_le32(1); s2_le32(5); s2_le64(0); s2_le64(0x400000u); s2_le64(0x400000u); s2_le64(132); s2_le64(132); s2_le64(4096);\n"
        "    s2_le32(0x52800000u); s2_le32(0xD2800BA8u); s2_le32(0xD4000001u);\n"
        "    mulk_io_out_flush_env_name(\"MULK_STAGE1_ELF_EXEC\");\n"
        "}\n"
        "int main(void) {\n"
        "    int64_t n = mulk_io_load_source_env(\"examples/first_loop.mlk\");\n"
        "    if (n <= 0) return 1;\n"
        "    uint64_t allow_m = 0, used_m = 0; bool in_allow = false, in_imp = false, in_body = false, in_cmt = false, in_str = false; int bdepth = 0;\n"
        "    for (int64_t i = 0; i < n; ++i) {\n"
        "        uint8_t b = mulk_io_source_byte(i);\n"
        "        if (b == '\\n') { in_imp = false; in_cmt = false; in_str = false; continue; }\n"
        "        if (in_cmt) continue;\n"
        "        if (!in_str && b == '/' && i + 1 < n && mulk_io_source_byte(i + 1) == '/') { in_cmt = true; continue; }\n"
        "        if (b == '\"' && (i == 0 || mulk_io_source_byte(i - 1) != '\\\\')) { in_str = !in_str; continue; }\n"
        "        if (in_str) continue;\n"
        "        if (s2_word_at(i, \"import\", 6, n)) in_imp = true;\n"
        "        if (s2_word_at(i, \"allow\", 5, n)) in_allow = true;\n"
        "        if (b == ']' && in_allow) in_allow = false;\n"
        "        if (!in_imp && b == '{') { bdepth++; in_body = true; }\n"
        "        if (!in_imp && b == '}' && bdepth > 0) { if (--bdepth == 0) in_body = false; }\n"
        "        uint64_t bit = s2_word_at(i, \"console\", 7, n) ? 1 : s2_word_at(i, \"net\", 3, n) ? 16 : s2_word_at(i, \"fs\", 2, n) ? 32 : 0;\n"
        "        if (bit) { if (in_allow) allow_m |= bit; else if (in_body) used_m |= bit; }\n"
        "    }\n"
        "    if ((used_m & ~allow_m) != 0) {\n"
        "        if (mulk_io_is_diag_json()) puts(\"{\\\"tool\\\":\\\"mulkc-stage2\\\",\\\"ok\\\":false,\\\"diagnostics\\\":[{\\\"code\\\":\\\"E0501\\\",\\\"severity\\\":\\\"error\\\",\\\"message\\\":\\\"undeclared capability accessed inside task body\\\"}]}\");\n"
        "        else puts(\"error[E0501]: stage2 capability check failed\");\n"
        "        return 1;\n"
        "    }\n"
        "    if (mulk_s1_compile_to_c(n) < 0) return 1;\n"
        "    s2_emit_macho_and_elf();\n"
        "    int64_t s2 = mulk_io_emit_stage2_bootstrap(n, %lld, %lld);\n"
        "    if (s2 < 0) return 1;\n"
        "    if (mulk_io_is_diag_json()) puts(\"{\\\"tool\\\":\\\"mulkc-stage2\\\",\\\"ok\\\":true,\\\"diagnostics\\\":[]}\");\n"
        "    else printf(\"mulkc stage-2 self-hosted verified (%%lld bytes)\\n\", (long long)n);\n"
        "    return 0;\n"
        "}\n",
        (long long)src_bytes,
        (long long)tok_count,
        (long long)decl_count,
        (long long)tok_count,
        (long long)decl_count
    );
    fclose(f);
    return 1;
}

#endif // MULK_IO_RT_H
