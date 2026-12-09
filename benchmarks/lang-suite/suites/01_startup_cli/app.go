package main

import (
	"fmt"
	"os"
	"strconv"
)

func main() {
	a1 := ""
	if len(os.Args) > 1 {
		a1 = os.Args[1]
	}
	var a2 int64
	if len(os.Args) > 2 {
		a2, _ = strconv.ParseInt(os.Args[2], 10, 64)
	}
	v := a2 + int64(len(a1)) + int64(len(os.Args))
	fmt.Printf("BENCH sum=%d\n", v)
}
