package main

import "fmt"

func runRound(r int64) int64 {
	const n int64 = 20000
	var xs []int64
	mp := make(map[int64]int64)
	for i := int64(0); i < n; i++ {
		k := (i*2654435761 + r) % 100000007
		xs = append(xs, k)
		mp[k] = (i * 3) + 7
	}
	var acc int64
	for q := int64(0); q < 40000; q++ {
		probe := xs[q%n]
		if v, ok := mp[probe]; ok {
			acc += v
		}
	}
	for _, v := range xs {
		acc += v % 97
	}
	return acc
}

func main() {
	var total int64
	for r := int64(0); r < 350; r++ {
		total += runRound(r)
	}
	fmt.Printf("BENCH sum=%d\n", total)
}
