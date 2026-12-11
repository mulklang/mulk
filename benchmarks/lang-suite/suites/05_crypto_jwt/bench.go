package main

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"fmt"
	"strings"
	"time"
)

func main() {
	hdr := []byte(`{"alg":"HS256","typ":"JWT"}`)
	pay := []byte(`{"sub":"u1","role":"admin","exp":4102444800}`)
	key := []byte("bench-hmac-secret-key-2026")
	const iters = 400000
	t0 := time.Now()
	var acc int64
	for i := 0; i < iters; i++ {
		signing := base64.RawURLEncoding.EncodeToString(hdr) + "." + base64.RawURLEncoding.EncodeToString(pay)
		m := hmac.New(sha256.New, key)
		m.Write([]byte(signing))
		mac := m.Sum(nil)
		tok := signing + "." + base64.RawURLEncoding.EncodeToString(mac)

		idx := strings.LastIndexByte(tok, '.')
		m2 := hmac.New(sha256.New, key)
		m2.Write([]byte(tok[:idx]))
		exp := m2.Sum(nil)
		got, _ := base64.RawURLEncoding.DecodeString(tok[idx+1:])
		dig := sha256.Sum256([]byte(tok))
		if hmac.Equal(exp, got) && (dig[0]|1) > 0 {
			acc++
		}
	}
	dt := time.Since(t0).Nanoseconds()
	ops := float64(iters) * 1e9 / float64(max(dt, 1))
	fmt.Printf("BENCH ns=%d val=%.1f unit=ops/s sum=%d\n", dt, ops, acc)
}
