package bucket

import "sync"

type Window struct {
	mu    sync.Mutex
	epoch int64
	used  int
}

func (w *Window) Allow(epoch int64, limit int) bool {
	w.mu.Lock()
	defer w.mu.Unlock()
	if epoch < w.epoch || limit <= 0 {
		return false
	}
	if epoch != w.epoch {
		w.epoch, w.used = epoch, 0
	}
	if w.used >= limit {
		return false
	}
	w.used++
	return true
}
