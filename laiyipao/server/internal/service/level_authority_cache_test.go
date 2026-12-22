// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"sync"
	"testing"
	"time"
)

// blockingLevelSource：加载会停在 release 上，用来观察锁与 singleflight。
type blockingLevelSource struct {
	mu      sync.Mutex
	loads   int
	started chan struct{}
	release chan struct{}
}

func newBlockingLevelSource() *blockingLevelSource {
	return &blockingLevelSource{started: make(chan struct{}, 1), release: make(chan struct{})}
}

func (b *blockingLevelSource) load(ctx context.Context) ([]generatedLevelRow, error) {
	b.mu.Lock()
	b.loads++
	b.mu.Unlock()
	select {
	case b.started <- struct{}{}:
	default:
	}
	<-b.release
	return []generatedLevelRow{fakeRow(1, "阻塞关", 777)}, nil
}

func (b *blockingLevelSource) loadWaves(ctx context.Context) (map[int][]waveRow, error) {
	return map[int][]waveRow{}, nil
}

func (b *blockingLevelSource) invalidate() {}

func (b *blockingLevelSource) loadCount() int {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.loads
}

// 性能回归（第二轮审计第 2 条）：并发读只查一次库（singleflight），
// 且加载期间读方不被写锁挡住。
func TestLevelAuthorityConcurrentLoadsOnce(t *testing.T) {
	src := newBlockingLevelSource()
	cache := newLevelAuthorityCache(src)
	const readers = 20
	errs := make(chan error, readers)
	for i := 0; i < readers; i++ {
		go func() {
			_, err := cache.get(context.Background())
			errs <- err
		}()
	}
	<-src.started // 第一个请求已进入加载

	// 加载期间带已取消 context 的读必须立刻放弃等待，而不是排队等加载。
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	canceled := make(chan error, 1)
	go func() {
		_, err := cache.get(ctx)
		canceled <- err
	}()
	select {
	case err := <-canceled:
		if !errors.Is(err, context.Canceled) {
			t.Fatalf("已取消的读应返回 context.Canceled，实际 %v", err)
		}
	case <-time.After(2 * time.Second):
		t.Fatal("已取消的读被加载阻塞：读方仍在等锁")
	}

	close(src.release)
	for i := 0; i < readers; i++ {
		if err := <-errs; err != nil {
			t.Fatalf("读 %d 失败：%v", i, err)
		}
	}
	if n := src.loadCount(); n != 1 {
		t.Fatalf("%d 个并发读只允许查库一次，实际 %d 次", readers, n)
	}
	// 加载完成后走缓存，不再查库。
	if _, err := cache.get(context.Background()); err != nil {
		t.Fatalf("缓存读失败：%v", err)
	}
	if n := src.loadCount(); n != 1 {
		t.Fatalf("TTL 内不应再查库，实际 %d 次", n)
	}
}

// 加载期间 invalidate 不能被阻塞（证明加载不在锁内）；
// 且被失效的那次加载不得写回缓存。
func TestLevelAuthorityInvalidateDuringLoad(t *testing.T) {
	src := newBlockingLevelSource()
	cache := newLevelAuthorityCache(src)
	done := make(chan error, 1)
	go func() {
		_, err := cache.get(context.Background())
		done <- err
	}()
	<-src.started

	inv := make(chan struct{})
	go func() {
		cache.invalidate()
		close(inv)
	}()
	select {
	case <-inv:
	case <-time.After(2 * time.Second):
		t.Fatal("invalidate 被加载阻塞：说明加载仍持锁")
	}

	close(src.release)
	if err := <-done; err != nil {
		t.Fatalf("首次加载失败：%v", err)
	}
	// release 已关闭，第二次加载会立即返回。
	if _, err := cache.get(context.Background()); err != nil {
		t.Fatalf("重读失败：%v", err)
	}
	if n := src.loadCount(); n != 2 {
		t.Fatalf("失效后应重新加载，实际 %d 次", n)
	}
}

// panickingLevelSource：第一次加载 panic，之后正常返回。
type panickingLevelSource struct {
	mu    sync.Mutex
	loads int
}

func (p *panickingLevelSource) load(ctx context.Context) ([]generatedLevelRow, error) {
	p.mu.Lock()
	p.loads++
	n := p.loads
	p.mu.Unlock()
	if n == 1 {
		panic("level source boom")
	}
	return []generatedLevelRow{fakeRow(1, "恢复关", 778)}, nil
}

func (p *panickingLevelSource) loadWaves(ctx context.Context) (map[int][]waveRow, error) {
	return map[int][]waveRow{}, nil
}

func (p *panickingLevelSource) invalidate() {}

// loader panic 不得毒化 singleflight：收尾（loading=nil + close(wait)）必须
// 在 panic 展开时也执行，否则之后每个读都卡到 ctx 超时。
func TestLevelAuthorityPanickingLoadDoesNotPoisonCache(t *testing.T) {
	src := &panickingLevelSource{}
	cache := newLevelAuthorityCache(src)

	func() {
		defer func() {
			if recover() == nil {
				t.Fatal("第一次加载应 panic")
			}
		}()
		_, _ = cache.get(context.Background())
	}()

	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()
	snap, err := cache.get(ctx)
	if err != nil {
		t.Fatalf("panic 之后重读失败（singleflight 被毒化）：%v", err)
	}
	if len(snap.levels) != 1 {
		t.Fatalf("应拿到重新加载的快照，实际 %d 关", len(snap.levels))
	}
	src.mu.Lock()
	n := src.loads
	src.mu.Unlock()
	if n != 2 {
		t.Fatalf("panic 后应重试加载一次，实际加载 %d 次", n)
	}
}
