// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
	"time"
)

// flush 期间在途加载完成时，不得把旧值写回缓存（否则失效最多变成
// 再等一个 TTL，运营点「刷新」也刷不掉）。
func TestTTLCacheFlushDuringLoadDoesNotCacheStaleValue(t *testing.T) {
	var c ttlCache[int]
	started := make(chan struct{})
	release := make(chan struct{})
	done := make(chan struct{})
	var got int
	var err error
	go func() {
		defer close(done)
		got, err = c.getOrLoad(context.Background(), time.Now(), time.Minute,
			func(context.Context) (int, error) {
				close(started)
				<-release
				return 42, nil
			})
	}()
	<-started
	c.flush() // 加载途中失效
	close(release)
	<-done
	if err != nil || got != 42 {
		t.Fatalf("在途加载应正常返回：got=%d err=%v", got, err)
	}
	if v, ok := c.get(time.Now(), time.Minute); ok {
		t.Fatalf("flush 之后不得把在途加载的旧值写回缓存：get=%d", v)
	}
}

// 正常路径：加载成功后应当缓存，下一次直接命中。
func TestTTLCacheCachesAfterLoad(t *testing.T) {
	var c ttlCache[int]
	calls := 0
	load := func(context.Context) (int, error) { calls++; return 7, nil }
	if v, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, load); err != nil || v != 7 {
		t.Fatalf("首次加载：v=%d err=%v", v, err)
	}
	if v, ok := c.get(time.Now(), time.Minute); !ok || v != 7 {
		t.Fatalf("加载成功应写入缓存：v=%d ok=%v", v, ok)
	}
	if v, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, load); err != nil || v != 7 || calls != 1 {
		t.Fatalf("第二次应命中缓存：v=%d err=%v calls=%d", v, err, calls)
	}
}
