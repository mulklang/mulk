package main

import (
	"fmt"
	"sort"
	"time"
)

func main() {
	const N = 400
	period := 500 * time.Microsecond
	t0 := time.Now()
	next := t0.Add(period)
	jit := make([]int64, N)
	for i := 0; i < N; i++ {
		if d := time.Until(next); d > 0 {
			time.Sleep(d)
		}
		actual := time.Now()
		diff := actual.Sub(next).Nanoseconds()
		if diff < 0 {
			diff = -diff
		}
		jit[i] = diff
		next = next.Add(period)
	}
	dt := time.Since(t0).Nanoseconds()
	sort.Slice(jit, func(i, j int) bool { return jit[i] < jit[j] })
	nMax := float64(N - 1)
	p99Us := float64(jit[int(nMax*0.99)]) / 1000.0
	fmt.Printf("BENCH ns=%d val=%.1f unit=p99_us sum=%d\n", dt, p99Us, N)
}
