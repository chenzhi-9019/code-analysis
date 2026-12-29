package bucket

import "testing"

func TestStaleEpoch(t *testing.T) {
	var w Window
	if !w.Allow(4, 1) || w.Allow(3, 1) || w.Allow(4, 1) {
		t.Fatal("stale request reset capacity")
	}
	if w.Allow(5, 0) || !w.Allow(5, 1) {
		t.Fatal("next window")
	}
}

func TestConcurrentLimit(t *testing.T) {
	var w Window
	results := make(chan bool, 32)
	for i := 0; i < 32; i++ {
		go func() { results <- w.Allow(9, 3) }()
	}
	accepted := 0
	for i := 0; i < 32; i++ {
		if <-results {
			accepted++
		}
	}
	if accepted != 3 {
		t.Fatalf("accepted %d", accepted)
	}
}
