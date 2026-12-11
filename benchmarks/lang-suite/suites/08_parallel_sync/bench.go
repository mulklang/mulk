package main

import (
	"fmt"
	"sync"
	"sync/atomic"
	"time"
)

func main() {
	var hits atomic.Int64
	var wg sync.WaitGroup
	wg.Add(8)
	t0 := time.Now()
	for tid := int64(1); tid <= 8; tid++ {
		go func(seed int64) {
			defer wg.Done()
			s := seed
			for i := int64(0); i < 4000000; i++ {
				s += (i * 17) + 31
				if (i & 3) == 0 {
					hits.Add(1)
				}
			}
		}(tid)
	}
	wg.Wait()
	dt := time.Since(t0).Nanoseconds()
	total := hits.Load()
	ops := float64(total) * 1e9 / float64(max(dt, 1))
	fmt.Printf("BENCH ns=%d val=%.1f unit=ops/s sum=%d\n", dt, ops, total)
}
