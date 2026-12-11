package main

import (
	"encoding/json"
	"fmt"
	"time"
)

type Payload struct {
	User struct {
		ID     int64  `json:"id"`
		Role   string `json:"role"`
		Active bool   `json:"active"`
		Tier   string `json:"tier"`
	} `json:"user"`
	Meta struct {
		Region  string `json:"region"`
		Retries int64  `json:"retries"`
	} `json:"meta"`
	Tags []string `json:"tags"`
}

func main() {
	raw := []byte(`{"user":{"id":42,"role":"admin","active":true,"tier":"enterprise"},"meta":{"region":"us-east-1","retries":3},"tags":["prod","mlk"]}`)
	const iters = 2500000
	t0 := time.Now()
	var acc int64
	for i := 0; i < iters; i++ {
		var p Payload
		if err := json.Unmarshal(raw, &p); err == nil {
			act := int64(0)
			if p.User.Active {
				act = 1
			}
			acc += p.User.ID + p.Meta.Retries + act + int64(len(p.User.Role))
		}
	}
	dt := time.Since(t0).Nanoseconds()
	ops := float64(iters) * 1e9 / float64(max(dt, 1))
	fmt.Printf("BENCH ns=%d val=%.1f unit=ops/s sum=%d\n", dt, ops, acc)
}
