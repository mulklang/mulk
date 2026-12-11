package main

import (
	"fmt"
	"strconv"
	"strings"
	"time"
)

func main() {
	var sb strings.Builder
	t0 := time.Now()
	var acc int64 = 0
	for r := int64(0); r < 1000; r++ {
		sb.Reset()
		for i := int64(0); i < 10000; i++ {
			sb.WriteString("id=")
			sb.WriteString(strconv.FormatInt(i, 10))
			sb.WriteString(",val=")
			sb.WriteString(strconv.FormatInt(i*7+r, 10))
			sb.WriteByte('\n')
		}
		str := sb.String()
		acc += int64(len(str))
		if strings.Contains(str, "id=9999,") {
			acc++
		}
	}
	dt := time.Since(t0).Nanoseconds()
	if dt < 1 {
		dt = 1
	}
	ops := 10000000.0 * 1e9 / float64(dt)
	fmt.Printf("BENCH ns=%d val=%.1f unit=rows/s sum=%d\n", dt, ops, acc)
}
