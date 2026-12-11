package main

import "fmt"

func countPrimes(limit int64) int64 {
	var count int64
	for n := int64(2); n <= limit; n++ {
		isP := int64(1)
		for d := int64(2); d*d <= n; d++ {
			if n%d == 0 {
				isP = 0
				break
			}
		}
		count += isP
	}
	return count
}

func matmulTrace(n int) float64 {
	size := n * n
	a := make([]float64, size)
	b := make([]float64, size)
	va, vb := 0.01, 0.02
	for idx := 0; idx < size; idx++ {
		a[idx] = va
		b[idx] = vb
		va += 0.013
		if va > 0.97 {
			va -= 0.97
		}
		vb += 0.017
		if vb > 0.89 {
			vb -= 0.89
		}
	}
	var diagSum float64
	for i := 0; i < n; i++ {
		var acc float64
		rowOff := i * n
		for k := 0; k < n; k++ {
			acc += a[rowOff+k] * b[k*n+i]
		}
		diagSum += acc
	}
	return diagSum
}

func main() {
	var primes int64
	var matAcc float64
	for round := int64(0); round < 24; round++ {
		primes += countPrimes(250000 + round)
		for rep := 0; rep < 12; rep++ {
			matAcc += matmulTrace(160)
		}
	}
	check := primes
	if matAcc > 1000.0 {
		check++
	}
	fmt.Printf("BENCH sum=%d\n", check)
}
