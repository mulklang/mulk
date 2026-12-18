// std/fmt/markdown_rt.h
// Zero-Heap GitHub-Flavored Markdown Parser & XSS-Safe HTML Renderer
#ifndef MULK_FMT_MARKDOWN_RT_H
#define MULK_FMT_MARKDOWN_RT_H

#include <ctype.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_MD_UNUSED __attribute__((unused))
#else
#define MULK_MD_UNUSED
#endif

enum {
    MULK_MD_SLOTS = 8,
    MULK_MD_BUF = 32768
};

MULK_MD_UNUSED static _Thread_local char mulk_md_slots[MULK_MD_SLOTS][MULK_MD_BUF];
MULK_MD_UNUSED static _Thread_local size_t mulk_md_slot_idx = 0;

typedef struct {
    char* data;
    size_t len;
    size_t cap;
} MulkMdBuf;

static inline char* mulk_md_next_slot(void) {
    size_t idx = mulk_md_slot_idx;
    mulk_md_slot_idx = (idx + 1u) % MULK_MD_SLOTS;
    char* s = mulk_md_slots[idx];
    s[0] = '\0';
    return s;
}

static inline void mulk_md_buf_init(MulkMdBuf* b, char* backing, size_t cap) {
    b->data = backing;
    b->len = 0;
    b->cap = cap;
    if (cap > 0) b->data[0] = '\0';
}

static inline void mulk_md_putc(MulkMdBuf* b, char c) {
    if (b->len + 1u < b->cap) {
        b->data[b->len++] = c;
        b->data[b->len] = '\0';
    }
}

static inline void mulk_md_puts(MulkMdBuf* b, const char* s) {
    if (!s) return;
    while (*s && b->len + 1u < b->cap) {
        b->data[b->len++] = *s++;
    }
    if (b->cap > 0) b->data[b->len] = '\0';
}

static inline void mulk_md_putn(MulkMdBuf* b, const char* s, size_t n) {
    if (!s) return;
    for (size_t i = 0; i < n && b->len + 1u < b->cap; i++) {
        b->data[b->len++] = s[i];
    }
    if (b->cap > 0) b->data[b->len] = '\0';
}

static inline void mulk_md_put_html_esc(MulkMdBuf* b, const char* s, size_t n) {
    for (size_t i = 0; i < n; i++) {
        char c = s[i];
        switch (c) {
            case '&': mulk_md_puts(b, "&amp;"); break;
            case '<': mulk_md_puts(b, "&lt;"); break;
            case '>': mulk_md_puts(b, "&gt;"); break;
            case '"': mulk_md_puts(b, "&quot;"); break;
            case '\'': mulk_md_puts(b, "&#39;"); break;
            default: mulk_md_putc(b, c); break;
        }
    }
}

static inline void mulk_md_put_json_esc(MulkMdBuf* b, const char* s, size_t n) {
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        switch (c) {
            case '"': mulk_md_puts(b, "\\\""); break;
            case '\\': mulk_md_puts(b, "\\\\"); break;
            case '\n': mulk_md_puts(b, "\\n"); break;
            case '\r': mulk_md_puts(b, "\\r"); break;
            case '\t': mulk_md_puts(b, "\\t"); break;
            default:
                if (c >= 0x20) mulk_md_putc(b, (char)c);
                break;
        }
    }
}

static inline void mulk_md_put_slug(MulkMdBuf* b, const char* s, size_t n) {
    int prev_dash = 0;
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        if (isalnum(c)) {
            mulk_md_putc(b, (char)tolower(c));
            prev_dash = 0;
        } else if ((c == ' ' || c == '-' || c == '_') && !prev_dash && b->len > 0) {
            mulk_md_putc(b, '-');
            prev_dash = 1;
        }
    }
}

static inline int mulk_md_is_safe_url(const char* url, size_t n) {
    while (n > 0 && (*url == ' ' || *url == '\t')) { url++; n--; }
    while (n > 0 && (url[n - 1] == ' ' || url[n - 1] == '\t')) { n--; }
    if (n == 0) return 0;
    // Block javascript:, vbscript:, data: schemes case-insensitively
    char low[16];
    size_t k = 0;
    for (size_t i = 0; i < n && k < 15; i++) {
        unsigned char c = (unsigned char)url[i];
        if (c > ' ') low[k++] = (char)tolower(c);
    }
    low[k] = '\0';
    if (strncmp(low, "javascript:", 11) == 0 ||
        strncmp(low, "vbscript:", 9) == 0 ||
        strncmp(low, "data:", 5) == 0) {
        return 0;
    }
    return 1;
}

static inline void mulk_md_render_inline(MulkMdBuf* b, const char* s, size_t n) {
    size_t i = 0;
    while (i < n) {
        // Inline code: `...`
        if (s[i] == '`') {
            size_t j = i + 1;
            while (j < n && s[j] != '`') j++;
            if (j < n) {
                mulk_md_puts(b, "<code>");
                mulk_md_put_html_esc(b, s + i + 1, j - (i + 1));
                mulk_md_puts(b, "</code>");
                i = j + 1;
                continue;
            }
        }
        // Links: [text](url)
        if (s[i] == '[') {
            size_t rb = i + 1;
            while (rb < n && s[rb] != ']' && s[rb] != '\n') rb++;
            if (rb + 1 < n && s[rb] == ']' && s[rb + 1] == '(') {
                size_t rp = rb + 2;
                while (rp < n && s[rp] != ')' && s[rp] != '\n') rp++;
                if (rp < n && s[rp] == ')') {
                    const char* url = s + rb + 2;
                    size_t ulen = rp - (rb + 2);
                    if (mulk_md_is_safe_url(url, ulen)) {
                        mulk_md_puts(b, "<a href=\"");
                        mulk_md_put_html_esc(b, url, ulen);
                        mulk_md_puts(b, "\">");
                        mulk_md_render_inline(b, s + i + 1, rb - (i + 1));
                        mulk_md_puts(b, "</a>");
                    } else {
                        mulk_md_put_html_esc(b, s + i + 1, rb - (i + 1));
                    }
                    i = rp + 1;
                    continue;
                }
            }
        }
        // Bold: **text** or __text__
        if (i + 1 < n && ((s[i] == '*' && s[i + 1] == '*') || (s[i] == '_' && s[i + 1] == '_'))) {
            char mark = s[i];
            size_t end = i + 2;
            while (end + 1 < n && !(s[end] == mark && s[end + 1] == mark)) end++;
            if (end + 1 < n && s[end] == mark && s[end + 1] == mark) {
                mulk_md_puts(b, "<strong>");
                mulk_md_render_inline(b, s + i + 2, end - (i + 2));
                mulk_md_puts(b, "</strong>");
                i = end + 2;
                continue;
            }
        }
        // Italic: *text* or _text_
        if ((s[i] == '*' || s[i] == '_') && i + 1 < n && s[i + 1] != ' ') {
            char mark = s[i];
            size_t end = i + 1;
            while (end < n && s[end] != mark) end++;
            if (end < n && s[end] == mark && end > i + 1) {
                mulk_md_puts(b, "<em>");
                mulk_md_render_inline(b, s + i + 1, end - (i + 1));
                mulk_md_puts(b, "</em>");
                i = end + 1;
                continue;
            }
        }
        mulk_md_put_html_esc(b, s + i, 1);
        i++;
    }
}

static inline size_t mulk_md_trim_len(const char* s, size_t n) {
    while (n > 0 && (s[n - 1] == '\r' || s[n - 1] == ' ' || s[n - 1] == '\t')) n--;
    return n;
}

static inline int mulk_md_is_hr(const char* s, size_t n) {
    if (n < 3) return 0;
    char ch = s[0];
    if (ch != '-' && ch != '*' && ch != '_') return 0;
    int cnt = 0;
    for (size_t i = 0; i < n; i++) {
        if (s[i] == ch) cnt++;
        else if (s[i] != ' ') return 0;
    }
    return cnt >= 3;
}

static inline int mulk_md_is_ordered_item(const char* s, size_t n, size_t* skip) {
    size_t i = 0;
    while (i < n && isdigit((unsigned char)s[i])) i++;
    if (i > 0 && i + 1 < n && s[i] == '.' && s[i + 1] == ' ') {
        *skip = i + 2;
        return 1;
    }
    return 0;
}

static inline const char* mulk_md_to_html(const char* md) {
    char* out = mulk_md_next_slot();
    if (!md) return out;
    MulkMdBuf b;
    mulk_md_buf_init(&b, out, MULK_MD_BUF);

    const char* p = md;
    int in_fence = 0;
    int in_ul = 0;
    int in_ol = 0;
    int in_quote = 0;

    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t raw_len = nl ? (size_t)(nl - p) : strlen(p);
        size_t len = mulk_md_trim_len(p, raw_len);
        const char* l = p;
        p = nl ? (nl + 1) : (p + raw_len);

        // Code fence toggle (``` or ~~~)
        if (len >= 3 && ((l[0] == '`' && l[1] == '`' && l[2] == '`') ||
                         (l[0] == '~' && l[1] == '~' && l[2] == '~'))) {
            if (!in_fence) {
                if (in_ul) { mulk_md_puts(&b, "</ul>\n"); in_ul = 0; }
                if (in_ol) { mulk_md_puts(&b, "</ol>\n"); in_ol = 0; }
                if (in_quote) { mulk_md_puts(&b, "</blockquote>\n"); in_quote = 0; }
                const char* lang = l + 3;
                size_t llen = len - 3;
                while (llen > 0 && *lang == ' ') { lang++; llen--; }
                if (llen > 0) {
                    mulk_md_puts(&b, "<pre><code class=\"language-");
                    mulk_md_put_html_esc(&b, lang, llen);
                    mulk_md_puts(&b, "\">");
                } else {
                    mulk_md_puts(&b, "<pre><code>");
                }
                in_fence = 1;
            } else {
                mulk_md_puts(&b, "</code></pre>\n");
                in_fence = 0;
            }
            continue;
        }
        if (in_fence) {
            mulk_md_put_html_esc(&b, l, raw_len);
            mulk_md_putc(&b, '\n');
            continue;
        }

        // Skip leading indentation up to 3 spaces for block detection
        size_t ind = 0;
        while (ind < len && l[ind] == ' ') ind++;
        const char* t = l + ind;
        size_t tlen = len - ind;

        if (tlen == 0) {
            if (in_ul) { mulk_md_puts(&b, "</ul>\n"); in_ul = 0; }
            if (in_ol) { mulk_md_puts(&b, "</ol>\n"); in_ol = 0; }
            if (in_quote) { mulk_md_puts(&b, "</blockquote>\n"); in_quote = 0; }
            continue;
        }

        // Headings: # .. ######
        if (t[0] == '#') {
            int lvl = 0;
            while (lvl < 6 && (size_t)lvl < tlen && t[lvl] == '#') lvl++;
            if (lvl >= 1 && lvl <= 6 && ((size_t)lvl < tlen && t[lvl] == ' ')) {
                if (in_ul) { mulk_md_puts(&b, "</ul>\n"); in_ul = 0; }
                if (in_ol) { mulk_md_puts(&b, "</ol>\n"); in_ol = 0; }
                if (in_quote) { mulk_md_puts(&b, "</blockquote>\n"); in_quote = 0; }
                const char* htxt = t + lvl + 1;
                size_t hlen = tlen - (size_t)(lvl + 1);
                char tag[4];
                snprintf(tag, sizeof(tag), "h%d", lvl);
                mulk_md_putc(&b, '<'); mulk_md_puts(&b, tag); mulk_md_puts(&b, " id=\"");
                mulk_md_put_slug(&b, htxt, hlen);
                mulk_md_puts(&b, "\">");
                mulk_md_render_inline(&b, htxt, hlen);
                mulk_md_puts(&b, "</"); mulk_md_puts(&b, tag); mulk_md_puts(&b, ">\n");
                continue;
            }
        }

        // Horizontal rule
        if (mulk_md_is_hr(t, tlen)) {
            if (in_ul) { mulk_md_puts(&b, "</ul>\n"); in_ul = 0; }
            if (in_ol) { mulk_md_puts(&b, "</ol>\n"); in_ol = 0; }
            if (in_quote) { mulk_md_puts(&b, "</blockquote>\n"); in_quote = 0; }
            mulk_md_puts(&b, "<hr />\n");
            continue;
        }

        // Blockquote
        if (t[0] == '>') {
            if (in_ul) { mulk_md_puts(&b, "</ul>\n"); in_ul = 0; }
            if (in_ol) { mulk_md_puts(&b, "</ol>\n"); in_ol = 0; }
            if (!in_quote) { mulk_md_puts(&b, "<blockquote>\n"); in_quote = 1; }
            const char* q = t + 1;
            size_t qlen = tlen - 1;
            if (qlen > 0 && *q == ' ') { q++; qlen--; }
            mulk_md_puts(&b, "<p>");
            mulk_md_render_inline(&b, q, qlen);
            mulk_md_puts(&b, "</p>\n");
            continue;
        }
        if (in_quote) { mulk_md_puts(&b, "</blockquote>\n"); in_quote = 0; }

        // Unordered / Task list
        if (tlen >= 2 && (t[0] == '-' || t[0] == '*' || t[0] == '+') && t[1] == ' ') {
            if (in_ol) { mulk_md_puts(&b, "</ol>\n"); in_ol = 0; }
            if (!in_ul) { mulk_md_puts(&b, "<ul>\n"); in_ul = 1; }
            const char* item = t + 2;
            size_t ilen = tlen - 2;
            mulk_md_puts(&b, "<li>");
            if (ilen >= 4 && item[0] == '[' && (item[1] == 'x' || item[1] == 'X' || item[1] == ' ') && item[2] == ']' && item[3] == ' ') {
                mulk_md_puts(
                    &b,
                    (item[1] == 'x' || item[1] == 'X')
                        ? "<input type=\"checkbox\" checked disabled /> "
                        : "<input type=\"checkbox\" disabled /> "
                );
                item += 4;
                ilen -= 4;
            }
            mulk_md_render_inline(&b, item, ilen);
            mulk_md_puts(&b, "</li>\n");
            continue;
        }

        // Ordered list
        size_t oskip = 0;
        if (mulk_md_is_ordered_item(t, tlen, &oskip)) {
            if (in_ul) { mulk_md_puts(&b, "</ul>\n"); in_ul = 0; }
            if (!in_ol) { mulk_md_puts(&b, "<ol>\n"); in_ol = 1; }
            mulk_md_puts(&b, "<li>");
            mulk_md_render_inline(&b, t + oskip, tlen - oskip);
            mulk_md_puts(&b, "</li>\n");
            continue;
        }

        if (in_ul) { mulk_md_puts(&b, "</ul>\n"); in_ul = 0; }
        if (in_ol) { mulk_md_puts(&b, "</ol>\n"); in_ol = 0; }

        // Pipe table row
        if (t[0] == '|' && t[tlen - 1] == '|') {
            int is_sep = 1;
            for (size_t k = 0; k < tlen; k++) {
                char c = t[k];
                if (c != '|' && c != '-' && c != ':' && c != ' ') { is_sep = 0; break; }
            }
            if (!is_sep) {
                mulk_md_puts(&b, "<table><tr>");
                size_t cstart = 1;
                for (size_t k = 1; k < tlen; k++) {
                    if (t[k] == '|') {
                        const char* cell = t + cstart;
                        size_t clen = k - cstart;
                        while (clen > 0 && *cell == ' ') { cell++; clen--; }
                        while (clen > 0 && cell[clen - 1] == ' ') { clen--; }
                        mulk_md_puts(&b, "<td>");
                        mulk_md_render_inline(&b, cell, clen);
                        mulk_md_puts(&b, "</td>");
                        cstart = k + 1;
                    }
                }
                mulk_md_puts(&b, "</tr></table>\n");
            }
            continue;
        }

        // Paragraph
        mulk_md_puts(&b, "<p>");
        mulk_md_render_inline(&b, t, tlen);
        mulk_md_puts(&b, "</p>\n");
    }

    if (in_fence) mulk_md_puts(&b, "</code></pre>\n");
    if (in_ul) mulk_md_puts(&b, "</ul>\n");
    if (in_ol) mulk_md_puts(&b, "</ol>\n");
    if (in_quote) mulk_md_puts(&b, "</blockquote>\n");
    return out;
}

static inline const char* mulk_md_to_document_html(const char* title, const char* md) {
    const char* body = mulk_md_to_html(md);
    char* doc = mulk_md_next_slot();
    MulkMdBuf b;
    mulk_md_buf_init(&b, doc, MULK_MD_BUF);
    mulk_md_puts(&b, "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"/>");
    mulk_md_puts(&b, "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"/>");
    mulk_md_puts(&b, "<title>");
    mulk_md_put_html_esc(&b, title ? title : "Mulk Markdown Preview", title ? strlen(title) : 21);
    mulk_md_puts(&b, "</title><style>");
    mulk_md_puts(&b, "body{font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;max-width:920px;margin:32px auto;padding:0 24px;line-height:1.65;color:#1f2328;background:#ffffff;}");
    mulk_md_puts(&b, "@media(prefers-color-scheme:dark){body{color:#e6edf3;background:#0d1117;}pre,code{background:#161b22;border-color:#30363d;}blockquote{color:#8b949e;border-left-color:#3b434b;}table td{border-color:#30363d;}a{color:#58a6ff;}}");
    mulk_md_puts(&b, "pre{padding:14px 16px;border-radius:8px;overflow:auto;border:1px solid #d0d7de;background:#f6f8fa;}code{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:0.9em;padding:2px 5px;border-radius:4px;background:#eff1f3;}pre code{padding:0;background:transparent;}blockquote{margin:12px 0;padding:4px 16px;border-left:4px solid #d0d7de;color:#57606a;}table{border-collapse:collapse;width:100%;margin:8px 0;}table td{border:1px solid #d0d7de;padding:6px 12px;}h1,h2,h3{border-bottom:1px solid #d8dee433;padding-bottom:6px;margin-top:24px;}");
    mulk_md_puts(&b, "</style></head><body>\n");
    mulk_md_puts(&b, body);
    mulk_md_puts(&b, "\n</body></html>\n");
    return doc;
}

static inline const char* mulk_md_extract_headings_json(const char* md) {
    char* out = mulk_md_next_slot();
    MulkMdBuf b;
    mulk_md_buf_init(&b, out, MULK_MD_BUF);
    mulk_md_putc(&b, '[');
    if (!md) { mulk_md_putc(&b, ']'); return out; }

    const char* p = md;
    int in_fence = 0;
    long long line_no = 0;
    int first = 1;
    while (*p) {
        line_no++;
        const char* nl = strchr(p, '\n');
        size_t len = mulk_md_trim_len(p, nl ? (size_t)(nl - p) : strlen(p));
        const char* l = p;
        p = nl ? (nl + 1) : (p + strlen(p));
        if (len >= 3 && ((l[0] == '`' && l[1] == '`' && l[2] == '`') || (l[0] == '~' && l[1] == '~' && l[2] == '~'))) {
            in_fence = !in_fence;
            continue;
        }
        if (in_fence) continue;
        size_t ind = 0;
        while (ind < len && l[ind] == ' ') ind++;
        const char* t = l + ind;
        size_t tlen = len - ind;
        int lvl = 0;
        while (lvl < 6 && (size_t)lvl < tlen && t[lvl] == '#') lvl++;
        if (lvl >= 1 && (size_t)lvl < tlen && t[lvl] == ' ') {
            const char* txt = t + lvl + 1;
            size_t txt_len = tlen - (size_t)(lvl + 1);
            if (!first) mulk_md_putc(&b, ',');
            first = 0;
            char numbuf[32];
            snprintf(numbuf, sizeof(numbuf), "%d", lvl);
            mulk_md_puts(&b, "{\"level\":");
            mulk_md_puts(&b, numbuf);
            mulk_md_puts(&b, ",\"line\":");
            snprintf(numbuf, sizeof(numbuf), "%lld", line_no);
            mulk_md_puts(&b, numbuf);
            mulk_md_puts(&b, ",\"text\":\"");
            mulk_md_put_json_esc(&b, txt, txt_len);
            mulk_md_puts(&b, "\",\"slug\":\"");
            mulk_md_put_slug(&b, txt, txt_len);
            mulk_md_puts(&b, "\"}");
        }
    }
    mulk_md_putc(&b, ']');
    return out;
}

static inline const char* mulk_md_extract_code_blocks_json(const char* md, const char* lang_filter) {
    char* out = mulk_md_next_slot();
    MulkMdBuf b;
    mulk_md_buf_init(&b, out, MULK_MD_BUF);
    mulk_md_putc(&b, '[');
    if (!md) { mulk_md_putc(&b, ']'); return out; }

    const char* p = md;
    int in_fence = 0;
    long long line_no = 0;
    long long start_line = 0;
    char cur_lang[64];
    cur_lang[0] = '\0';
    const char* code_start = NULL;
    int first = 1;

    while (*p) {
        line_no++;
        const char* nl = strchr(p, '\n');
        size_t raw_len = nl ? (size_t)(nl - p) : strlen(p);
        size_t len = mulk_md_trim_len(p, raw_len);
        const char* l = p;
        const char* next_p = nl ? (nl + 1) : (p + raw_len);
        if (len >= 3 && l[0] == '`' && l[1] == '`' && l[2] == '`') {
            if (!in_fence) {
                const char* lg = l + 3;
                size_t llen = len - 3;
                while (llen > 0 && *lg == ' ') { lg++; llen--; }
                if (llen >= sizeof(cur_lang)) llen = sizeof(cur_lang) - 1;
                memcpy(cur_lang, lg, llen);
                cur_lang[llen] = '\0';
                start_line = line_no;
                code_start = next_p;
                in_fence = 1;
            } else {
                size_t code_len = (size_t)(l - code_start);
                if (!lang_filter || lang_filter[0] == '\0' || strcmp(lang_filter, cur_lang) == 0) {
                    if (!first) mulk_md_putc(&b, ',');
                    first = 0;
                    char numbuf[32];
                    snprintf(numbuf, sizeof(numbuf), "%lld", start_line);
                    mulk_md_puts(&b, "{\"lang\":\"");
                    mulk_md_put_json_esc(&b, cur_lang, strlen(cur_lang));
                    mulk_md_puts(&b, "\",\"line\":");
                    mulk_md_puts(&b, numbuf);
                    mulk_md_puts(&b, ",\"code\":\"");
                    mulk_md_put_json_esc(&b, code_start, code_len);
                    mulk_md_puts(&b, "\"}");
                }
                in_fence = 0;
            }
        }
        p = next_p;
    }
    mulk_md_putc(&b, ']');
    return out;
}

static inline int64_t mulk_md_count_words(const char* md) {
    if (!md) return 0;
    const char* p = md;
    int in_fence = 0;
    int64_t words = 0;
    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t len = mulk_md_trim_len(p, nl ? (size_t)(nl - p) : strlen(p));
        const char* l = p;
        p = nl ? (nl + 1) : (p + strlen(p));
        if (len >= 3 && ((l[0] == '`' && l[1] == '`' && l[2] == '`') || (l[0] == '~' && l[1] == '~' && l[2] == '~'))) {
            in_fence = !in_fence;
            continue;
        }
        if (in_fence) continue;
        int in_word = 0;
        for (size_t i = 0; i < len; i++) {
            unsigned char c = (unsigned char)l[i];
            if (isalnum(c)) {
                if (!in_word) { words++; in_word = 1; }
            } else {
                in_word = 0;
            }
        }
    }
    return words;
}

#endif
