package main

import (
	"fmt"
	"quota/bucket"
)

func main() {
	var quota bucket.Window
	fmt.Println(quota.Allow(1, 1), quota.Allow(1, 1))
}
