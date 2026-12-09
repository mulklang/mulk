// std/net/jwks_rt.h
// Asymmetric OIDC / JWKS (RS256 & ES256 P-256) JWT Verification via dlopen("libcrypto")
#ifndef MULK_JWKS_RT_H
#define MULK_JWKS_RT_H

#include "std/core/win_posix_compat.h"
#include "std/crypto/sha256_rt.h"
#include "std/net/http3_uring_rt.h"
#include "std/net/http_client_rt.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#if !defined(_WIN32)
#include <dlfcn.h>
#endif
#if !defined(_WIN32) || defined(__MINGW32__) || defined(__MINGW64__)
#include <pthread.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_JWKS_UNUSED __attribute__((unused))
#else
#define MULK_JWKS_UNUSED
#endif

typedef struct {
    int ready;
    void* lib;
    void* (*d2i_pubkey)(void**, const unsigned char**, long);
    void (*evp_pkey_free)(void*);
    void* (*md_ctx_new)(void);
    void (*md_ctx_free)(void*);
    const void* (*evp_sha256)(void);
    int (*digest_verify_init)(void*, void**, const void*, void*, void*);
    int (*digest_verify)(void*, const unsigned char*, size_t, const unsigned char*, size_t);
} MulkCryptoVerifyApi;

MULK_JWKS_UNUSED static MulkCryptoVerifyApi mulk_crypto_api;
MULK_JWKS_UNUSED static pthread_once_t mulk_crypto_once = PTHREAD_ONCE_INIT;

static void mulk_crypto_load_once(void) {
    static const char* LIBCRYPTO_CANDS[] = {
        "/opt/homebrew/opt/openssl/lib/libcrypto.dylib",
        "/opt/homebrew/opt/openssl@3/lib/libcrypto.3.dylib",
        "/opt/homebrew/lib/libcrypto.dylib",
        "/usr/local/opt/openssl/lib/libcrypto.dylib",
        "/usr/local/opt/openssl@3/lib/libcrypto.3.dylib",
        "libcrypto.so.3",
        "libcrypto.so",
        "libcrypto.4.dylib",
        "libcrypto.3.dylib",
        "libcrypto.dylib",
        "libcrypto-3-x64.dll",
        "libcrypto-3-arm64.dll",
        "libcrypto-3.dll",
        "libcrypto-1_1-x64.dll",
        "C:\\Program Files\\OpenSSL-Win64\\bin\\libcrypto-3-x64.dll",
        "C:\\Program Files\\Git\\mingw64\\bin\\libcrypto-3-x64.dll"
    };
    memset(&mulk_crypto_api, 0, sizeof(mulk_crypto_api));
    void* lib = NULL;
    for (size_t i = 0; i < sizeof(LIBCRYPTO_CANDS) / sizeof(LIBCRYPTO_CANDS[0]); ++i) {
        lib = dlopen(LIBCRYPTO_CANDS[i], RTLD_LAZY | RTLD_LOCAL);
        if (lib) break;
    }
    if (!lib) return;
    mulk_crypto_api.lib = lib;
    mulk_crypto_api.d2i_pubkey = (void* (*)(void**, const unsigned char**, long))dlsym(lib, "d2i_PUBKEY");
    mulk_crypto_api.evp_pkey_free = (void (*)(void*))dlsym(lib, "EVP_PKEY_free");
    mulk_crypto_api.md_ctx_new = (void* (*)(void))dlsym(lib, "EVP_MD_CTX_new");
    mulk_crypto_api.md_ctx_free = (void (*)(void*))dlsym(lib, "EVP_MD_CTX_free");
    mulk_crypto_api.evp_sha256 = (const void* (*)(void))dlsym(lib, "EVP_sha256");
    mulk_crypto_api.digest_verify_init = (int (*)(void*, void**, const void*, void*, void*))dlsym(lib, "EVP_DigestVerifyInit");
    mulk_crypto_api.digest_verify = (int (*)(void*, const unsigned char*, size_t, const unsigned char*, size_t))dlsym(lib, "EVP_DigestVerify");

    if (mulk_crypto_api.d2i_pubkey && mulk_crypto_api.evp_pkey_free &&
        mulk_crypto_api.md_ctx_new && mulk_crypto_api.md_ctx_free &&
        mulk_crypto_api.evp_sha256 && mulk_crypto_api.digest_verify_init &&
        mulk_crypto_api.digest_verify) {
        mulk_crypto_api.ready = 1;
    } else {
        dlclose(lib);
        mulk_crypto_api.lib = NULL;
    }
}

static inline int mulk_jwks_crypto_ready(void) {
    pthread_once(&mulk_crypto_once, mulk_crypto_load_once);
    return mulk_crypto_api.ready;
}

static inline size_t mulk_asn1_put_len(uint8_t* out, size_t len) {
    if (len < 128u) {
        out[0] = (uint8_t)len;
        return 1u;
    }
    if (len < 256u) {
        out[0] = 0x81u;
        out[1] = (uint8_t)len;
        return 2u;
    }
    out[0] = 0x82u;
    out[1] = (uint8_t)((len >> 8) & 0xFFu);
    out[2] = (uint8_t)(len & 0xFFu);
    return 3u;
}

static inline size_t mulk_asn1_wrap_tlv(
    uint8_t tag, const uint8_t* body, size_t body_len, uint8_t* out, size_t cap
) {
    uint8_t lbuf[4];
    size_t lsz = mulk_asn1_put_len(lbuf, body_len);
    if (1u + lsz + body_len > cap) return 0u;
    out[0] = tag;
    memcpy(out + 1u, lbuf, lsz);
    if (body_len > 0u) memcpy(out + 1u + lsz, body, body_len);
    return 1u + lsz + body_len;
}

static inline size_t mulk_asn1_put_unsigned_int(
    const uint8_t* mag, size_t mag_len, uint8_t* out, size_t cap
) {
    while (mag_len > 1u && mag[0] == 0x00u) {
        mag++;
        mag_len--;
    }
    uint8_t tmp[600];
    size_t off = 0u;
    if (mag_len == 0u || (mag[0] & 0x80u) != 0u) {
        tmp[off++] = 0x00u;
    }
    if (off + mag_len > sizeof(tmp)) return 0u;
    if (mag_len > 0u) {
        memcpy(tmp + off, mag, mag_len);
        off += mag_len;
    }
    return mulk_asn1_wrap_tlv(0x02u, tmp, off, out, cap);
}

/* Build ASN.1 DER SubjectPublicKeyInfo for RSA JWK (modulus n, exponent e) */
static inline size_t mulk_jwk_rsa_to_spki(
    const char* n_b64u, const char* e_b64u, uint8_t* out_der, size_t cap
) {
    uint8_t n_bytes[520], e_bytes[32];
    int64_t nlen = mulk_b64url_decode(n_b64u, strlen(n_b64u), n_bytes, sizeof(n_bytes));
    int64_t elen = mulk_b64url_decode(e_b64u, strlen(e_b64u), e_bytes, sizeof(e_bytes));
    if (nlen <= 0 || elen <= 0) return 0u;

    uint8_t int_n[540], int_e[48], rsa_body[600], rsa_seq[620], bs_body[624], bitstr[632];
    size_t nl = mulk_asn1_put_unsigned_int(n_bytes, (size_t)nlen, int_n, sizeof(int_n));
    size_t el = mulk_asn1_put_unsigned_int(e_bytes, (size_t)elen, int_e, sizeof(int_e));
    if (nl == 0u || el == 0u || nl + el > sizeof(rsa_body)) return 0u;
    memcpy(rsa_body, int_n, nl);
    memcpy(rsa_body + nl, int_e, el);
    size_t rsl = mulk_asn1_wrap_tlv(0x30u, rsa_body, nl + el, rsa_seq, sizeof(rsa_seq));
    if (rsl == 0u || 1u + rsl > sizeof(bs_body)) return 0u;
    bs_body[0] = 0x00u;
    memcpy(bs_body + 1u, rsa_seq, rsl);
    size_t bsl = mulk_asn1_wrap_tlv(0x03u, bs_body, 1u + rsl, bitstr, sizeof(bitstr));
    if (bsl == 0u) return 0u;

    /* AlgorithmIdentifier: SEQUENCE { OID rsaEncryption, NULL } */
    static const uint8_t RSA_ALGO[15] = {
        0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00
    };
    uint8_t spki_body[660];
    if (sizeof(RSA_ALGO) + bsl > sizeof(spki_body)) return 0u;
    memcpy(spki_body, RSA_ALGO, sizeof(RSA_ALGO));
    memcpy(spki_body + sizeof(RSA_ALGO), bitstr, bsl);
    return mulk_asn1_wrap_tlv(0x30u, spki_body, sizeof(RSA_ALGO) + bsl, out_der, cap);
}

/* Build 91-byte DER SubjectPublicKeyInfo for P-256 JWK (x, y) */
static inline size_t mulk_jwk_ec_p256_to_spki(
    const char* x_b64u, const char* y_b64u, uint8_t* out_der, size_t cap
) {
    static const uint8_t P256_PREFIX[26] = {
        0x30, 0x59, 0x30, 0x13,
        0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01,
        0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07,
        0x03, 0x42, 0x00
    };
    uint8_t xb[40], yb[40];
    int64_t xl = mulk_b64url_decode(x_b64u, strlen(x_b64u), xb, sizeof(xb));
    int64_t yl = mulk_b64url_decode(y_b64u, strlen(y_b64u), yb, sizeof(yb));
    if (xl != 32 || yl != 32 || cap < 91u) return 0u;
    memcpy(out_der, P256_PREFIX, 26u);
    out_der[26] = 0x04u;
    memcpy(out_der + 27u, xb, 32u);
    memcpy(out_der + 59u, yb, 32u);
    return 91u;
}

static inline size_t mulk_es256_sig_to_der(const uint8_t raw64[64], uint8_t* out_der, size_t cap) {
    uint8_t r_tlv[40], s_tlv[40], seq_body[80];
    size_t rl = mulk_asn1_put_unsigned_int(raw64, 32u, r_tlv, sizeof(r_tlv));
    size_t sl = mulk_asn1_put_unsigned_int(raw64 + 32u, 32u, s_tlv, sizeof(s_tlv));
    if (rl == 0u || sl == 0u || rl + sl > sizeof(seq_body)) return 0u;
    memcpy(seq_body, r_tlv, rl);
    memcpy(seq_body + rl, s_tlv, sl);
    return mulk_asn1_wrap_tlv(0x30u, seq_body, rl + sl, out_der, cap);
}

static inline int mulk_auth_json_extract(const char* json, const char* key, char* out, size_t cap, int* is_num) {
    if (is_num) *is_num = 0;
    if (!json || !key || !out || cap == 0u) return 0;
    out[0] = '\0';
    char pat[96];
    snprintf(pat, sizeof(pat), "\"%s\"", key);
    const char* p = strstr(json, pat);
    if (!p) return 0;
    p += strlen(pat);
    while (*p == ' ' || *p == '\t' || *p == ':') p++;
    if (*p == '"') {
        p++;
        size_t w = 0u;
        while (*p && *p != '"' && w + 1u < cap) {
            if (*p == '\\' && p[1]) p++;
            out[w++] = *p++;
        }
        out[w] = '\0';
        return 1;
    }
    if (*p == '-' || (*p >= '0' && *p <= '9')) {
        if (is_num) *is_num = 1;
        size_t w = 0u;
        while ((*p == '-' || (*p >= '0' && *p <= '9')) && w + 1u < cap) out[w++] = *p++;
        out[w] = '\0';
        return w > 0u ? 1 : 0;
    }
    return 0;
}

static inline int mulk_auth_split_verify_claims(
    const char* token, const char* expected_alg, const char* expected_iss, const char* expected_aud,
    char* out_hdr, size_t hdr_cap, char* out_kid, size_t kid_cap,
    size_t* out_signing_len, const char** out_sig_b64
) {
    if (!token) return 0;
    const char* dot1 = strchr(token, '.');
    if (!dot1 || dot1 == token) return 0;
    const char* dot2 = strchr(dot1 + 1, '.');
    if (!dot2 || dot2 == dot1 + 1 || strchr(dot2 + 1, '.') != NULL) return 0;

    uint8_t hbuf[512], pbuf[2048];
    int64_t hl = mulk_b64url_decode(token, (size_t)(dot1 - token), hbuf, sizeof(hbuf) - 1u);
    int64_t pl = mulk_b64url_decode(dot1 + 1, (size_t)(dot2 - (dot1 + 1)), pbuf, sizeof(pbuf) - 1u);
    if (hl <= 0 || pl <= 0) return 0;
    hbuf[hl] = '\0';
    pbuf[pl] = '\0';
    if (out_hdr && hdr_cap > 0u) snprintf(out_hdr, hdr_cap, "%s", (const char*)hbuf);

    char alg[32] = {0};
    if (!mulk_auth_json_extract((const char*)hbuf, "alg", alg, sizeof(alg), NULL)) return 0;
    if (expected_alg && expected_alg[0] && strcmp(alg, expected_alg) != 0) return 0;
    if (out_kid && kid_cap > 0u) (void)mulk_auth_json_extract((const char*)hbuf, "kid", out_kid, kid_cap, NULL);

    if (expected_iss && expected_iss[0]) {
        char iss[256];
        if (!mulk_auth_json_extract((const char*)pbuf, "iss", iss, sizeof(iss), NULL) ||
            strcmp(iss, expected_iss) != 0) return 0;
    }
    if (expected_aud && expected_aud[0]) {
        char aud[256];
        if (!mulk_auth_json_extract((const char*)pbuf, "aud", aud, sizeof(aud), NULL) ||
            strcmp(aud, expected_aud) != 0) return 0;
    }
    char exp_s[32];
    int is_num = 0;
    if (mulk_auth_json_extract((const char*)pbuf, "exp", exp_s, sizeof(exp_s), &is_num) && is_num) {
        int64_t exp_t = strtoll(exp_s, NULL, 10);
        if (exp_t < (int64_t)time(NULL)) return 0;
    }
    *out_signing_len = (size_t)(dot2 - token);
    *out_sig_b64 = dot2 + 1;
    return 1;
}

static inline int mulk_evp_verify_spki(
    const uint8_t* spki, size_t spki_len, const uint8_t* sig, size_t sig_len,
    const uint8_t* msg, size_t msg_len
) {
    if (!mulk_jwks_crypto_ready() || !spki || spki_len == 0u || !sig || sig_len == 0u) return 0;
    const unsigned char* p = (const unsigned char*)spki;
    void* pkey = mulk_crypto_api.d2i_pubkey(NULL, &p, (long)spki_len);
    if (!pkey) return 0;
    void* mctx = mulk_crypto_api.md_ctx_new();
    const void* md = mulk_crypto_api.evp_sha256();
    int ok = 0;
    if (mctx && md &&
        mulk_crypto_api.digest_verify_init(mctx, NULL, md, NULL, pkey) == 1 &&
        mulk_crypto_api.digest_verify(mctx, sig, sig_len, msg, msg_len) == 1) {
        ok = 1;
    }
    if (mctx) mulk_crypto_api.md_ctx_free(mctx);
    mulk_crypto_api.evp_pkey_free(pkey);
    return ok;
}

MULK_JWKS_UNUSED static inline int64_t mulk_auth_verify_jwt_rsa_jwk(
    const char* token, const char* n_b64u, const char* e_b64u,
    const char* expected_iss, const char* expected_aud
) {
    if (!n_b64u || !e_b64u) return 0;
    char hdr[512], kid[64];
    size_t slen = 0u;
    const char* sig_b64 = NULL;
    if (!mulk_auth_split_verify_claims(token, "RS256", expected_iss, expected_aud, hdr, sizeof(hdr), kid, sizeof(kid), &slen, &sig_b64)) {
        return 0;
    }
    uint8_t spki[700], sig[520];
    size_t spki_len = mulk_jwk_rsa_to_spki(n_b64u, e_b64u, spki, sizeof(spki));
    int64_t sig_len = mulk_b64url_decode(sig_b64, strlen(sig_b64), sig, sizeof(sig));
    if (spki_len == 0u || sig_len <= 0) return 0;
    return mulk_evp_verify_spki(spki, spki_len, sig, (size_t)sig_len, (const uint8_t*)token, slen) ? 1 : 0;
}

MULK_JWKS_UNUSED static inline int64_t mulk_auth_verify_jwt_ec_p256_jwk(
    const char* token, const char* x_b64u, const char* y_b64u,
    const char* expected_iss, const char* expected_aud
) {
    if (!x_b64u || !y_b64u) return 0;
    char hdr[512], kid[64];
    size_t slen = 0u;
    const char* sig_b64 = NULL;
    if (!mulk_auth_split_verify_claims(token, "ES256", expected_iss, expected_aud, hdr, sizeof(hdr), kid, sizeof(kid), &slen, &sig_b64)) {
        return 0;
    }
    uint8_t spki[96], raw_sig[72], der_sig[96];
    size_t spki_len = mulk_jwk_ec_p256_to_spki(x_b64u, y_b64u, spki, sizeof(spki));
    int64_t rlen = mulk_b64url_decode(sig_b64, strlen(sig_b64), raw_sig, sizeof(raw_sig));
    if (spki_len == 0u || rlen != 64) return 0;
    size_t der_len = mulk_es256_sig_to_der(raw_sig, der_sig, sizeof(der_sig));
    if (der_len == 0u) return 0;
    return mulk_evp_verify_spki(spki, spki_len, der_sig, der_len, (const uint8_t*)token, slen) ? 1 : 0;
}

/* Match JWK by `kid` & `alg` inside OIDC JWKS JSON (Cognito / IAM / Entra ID) and verify */
MULK_JWKS_UNUSED static inline int64_t mulk_auth_verify_oidc_jwks_json(
    const char* token, const char* jwks_json,
    const char* expected_iss, const char* expected_aud
) {
    if (!token || !jwks_json) return 0;
    char hdr[512], tok_kid[64] = {0}, tok_alg[32] = {0};
    size_t slen = 0u;
    const char* sig_b64 = NULL;
    if (!mulk_auth_split_verify_claims(token, NULL, expected_iss, expected_aud, hdr, sizeof(hdr), tok_kid, sizeof(tok_kid), &slen, &sig_b64)) {
        return 0;
    }
    if (!mulk_auth_json_extract(hdr, "alg", tok_alg, sizeof(tok_alg), NULL)) return 0;

    const char* p = strstr(jwks_json, "\"keys\"");
    if (!p) p = jwks_json;
    while ((p = strchr(p, '{')) != NULL) {
        const char* end = strchr(p, '}');
        if (!end) break;
        size_t klen = (size_t)(end - p + 1);
        if (klen < 1500u) {
            char kobj[1536];
            memcpy(kobj, p, klen);
            kobj[klen] = '\0';
            char kid[64] = {0}, kty[16] = {0};
            (void)mulk_auth_json_extract(kobj, "kid", kid, sizeof(kid), NULL);
            (void)mulk_auth_json_extract(kobj, "kty", kty, sizeof(kty), NULL);
            if (!tok_kid[0] || strcmp(tok_kid, kid) == 0) {
                if (strcmp(tok_alg, "RS256") == 0 && strcmp(kty, "RSA") == 0) {
                    char n[700], e[32];
                    if (mulk_auth_json_extract(kobj, "n", n, sizeof(n), NULL) &&
                        mulk_auth_json_extract(kobj, "e", e, sizeof(e), NULL) &&
                        mulk_auth_verify_jwt_rsa_jwk(token, n, e, expected_iss, expected_aud) == 1) {
                        return 1;
                    }
                } else if (strcmp(tok_alg, "ES256") == 0 && strcmp(kty, "EC") == 0) {
                    char x[128], y[128];
                    if (mulk_auth_json_extract(kobj, "x", x, sizeof(x), NULL) &&
                        mulk_auth_json_extract(kobj, "y", y, sizeof(y), NULL) &&
                        mulk_auth_verify_jwt_ec_p256_jwk(token, x, y, expected_iss, expected_aud) == 1) {
                        return 1;
                    }
                }
            }
        }
        p = end + 1;
    }
    return 0;
}

MULK_JWKS_UNUSED static char mulk_jwks_cached_url[256] = "";
MULK_JWKS_UNUSED static char mulk_jwks_cached_body[16384] = "";

MULK_JWKS_UNUSED static inline int64_t mulk_auth_verify_oidc_jwks_url(
    const char* token, const char* jwks_url,
    const char* expected_iss, const char* expected_aud
) {
    if (!token || !jwks_url || !jwks_url[0]) return 0;
    if (strcmp(mulk_jwks_cached_url, jwks_url) == 0 && mulk_jwks_cached_body[0]) {
        if (mulk_auth_verify_oidc_jwks_json(token, mulk_jwks_cached_body, expected_iss, expected_aud) == 1) {
            return 1;
        }
    }
    int status = 0;
    char body[16384];
    if (mulk_http_request("GET", jwks_url, "", NULL, 0u, 2500, &status, body, sizeof(body)) != 0 ||
        status < 200 || status >= 300) {
        return 0;
    }
    snprintf(mulk_jwks_cached_url, sizeof(mulk_jwks_cached_url), "%s", jwks_url);
    snprintf(mulk_jwks_cached_body, sizeof(mulk_jwks_cached_body), "%s", body);
    return mulk_auth_verify_oidc_jwks_json(token, body, expected_iss, expected_aud);
}

#endif
