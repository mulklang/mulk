package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"os"
	"strings"
	"time"
)

func main() {
	chunk := "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n"
	payload := []byte(strings.Repeat(chunk, 512))
	path := "/tmp/mulk_bench_io_go.dat"
	_ = os.Remove(path)

	t0 := time.Now()
	var acc int64 = 0
	for i := 0; i < 2800; i++ {
		if err := os.WriteFile(path, payload, 0644); err != nil {
			panic(err)
		}
		got, err := os.ReadFile(path)
		if err != nil {
			panic(err)
		}
		sum := sha256.Sum256(got)
		dig := hex.EncodeToString(sum[:])
		if len(got) == 32768 && len(dig) == 64 {
			acc += int64(len(got) + len(dig))
		}
	}
	dt := time.Since(t0).Nanoseconds()
	if dt < 1 {
		dt = 1
	}
	_ = os.Remove(path)
	ops := 2800.0 * 1e9 / float64(dt)
	fmt.Printf("BENCH ns=%d val=%.1f unit=files/s sum=%d\n", dt, ops, acc)
}
