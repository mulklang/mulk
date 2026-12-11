package main

import (
	"fmt"
	"math"
	"time"
)

type VecPt struct {
	id   string
	tag  string
	v    [4]float32
	norm float32
}

func int8Dot4(a0, a1, a2, a3, b0, b1, b2, b3 int64) int64 {
	return int64(int8(a0))*int64(int8(b0)) + int64(int8(a1))*int64(int8(b1)) +
		int64(int8(a2))*int64(int8(b2)) + int64(int8(a3))*int64(int8(b3))
}

func main() {
	pts := make([]VecPt, 200)
	for i := 0; i < 200; i++ {
		if i == 17 {
			pts[i].id = "vec_best"
			pts[i].v = [4]float32{0.99, 0.10, 0.05, 0.0}
		} else {
			pts[i].id = "vec_other"
			pts[i].v = [4]float32{
				0.90 - float32(i%10)*0.05,
				0.10 + float32(i%7)*0.08,
				0.05 + float32(i%5)*0.04,
				0.02,
			}
		}
		pts[i].tag = "ai"
		v := pts[i].v
		pts[i].norm = float32(math.Sqrt(float64(v[0]*v[0] + v[1]*v[1] + v[2]*v[2] + v[3]*v[3])))
	}
	qv := [4]float32{0.99, 0.10, 0.05, 0.0}
	qn := float32(math.Sqrt(float64(qv[0]*qv[0] + qv[1]*qv[1] + qv[2]*qv[2] + qv[3]*qv[3])))

	t0 := time.Now()
	var hits int64
	for q := 0; q < 850000; q++ {
		bestS := float32(-1e9)
		bestID := ""
		for i := range pts {
			if pts[i].tag != "ai" { continue }
			dot := pts[i].v[0]*qv[0] + pts[i].v[1]*qv[1] + pts[i].v[2]*qv[2] + pts[i].v[3]*qv[3]
			cosS := dot / (pts[i].norm * qn)
			if cosS > bestS {
				bestS = cosS
				bestID = pts[i].id
			}
		}
		if bestID == "vec_best" {
			hits++
		}
	}
	var dotAcc int64
	for k := int64(0); k < 4000000; k++ {
		a := (k % 7) - 3
		b := (k % 5) - 2
		dotAcc += int8Dot4(a, 2, b, 1, 3, -1, 4, 2)
	}
	dt := time.Since(t0).Nanoseconds()
	total := hits + dotAcc
	ops := float64(4850000) * 1e9 / float64(max(dt, 1))
	fmt.Printf("BENCH ns=%d val=%.1f unit=ops/s sum=%d\n", dt, ops, total)
}
