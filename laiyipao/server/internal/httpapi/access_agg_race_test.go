// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// accessAgg 是包级共享实例：requestLogger 每个请求 recordAccess 一次，
// /metrics 同时 snapshot。这个用例在 -race 下让写与快照真并发；
// 一旦 recordAccess/snapshot 的 mu 同步被拿掉，race detector 会直接报
// DATA RACE（真实运行时则是 fatal map 读写），而不是靠断言碰运气。

import (
	"fmt"
	"sync"
	"testing"
)

func TestAccessAggConcurrentRecordAndSnapshot(t *testing.T) {
	a := newAccessAgg()
	const (
		writers = 8
		readers = 4
		iters   = 200
	)
	var wg sync.WaitGroup
	for w := 0; w < writers; w++ {
		wg.Add(1)
		go func(w int) {
			defer wg.Done()
			for i := 0; i < iters; i++ {
				a.recordAccess(fmt.Sprintf("user#%d", w), 500, int64(w+1))
			}
		}(w)
	}
	for r := 0; r < readers; r++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := 0; i < iters; i++ {
				_ = a.snapshot()
			}
		}()
	}
	wg.Wait()

	// 计数不丢：8 个写者各 200 次 5xx。
	snap := a.snapshot()
	for w := 0; w < writers; w++ {
		id := fmt.Sprintf("user#%d", w)
		if got := snap.Counts[id]["5xx"]; got != iters {
			t.Fatalf("%s 5xx=%d，期望 %d（并发写丢计数）", id, got, iters)
		}
	}
}
