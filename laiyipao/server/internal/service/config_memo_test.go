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

// R667：/config 的内容版本按关卡快照代次记忆化，但代次一变必须重算。
func TestGameConfigVersionFollowsLevelSnapshot(t *testing.T) {
	ctx := context.Background()
	f := &tableAuthorityFake{rows: []generatedLevelRow{fakeRow(1, "A", 100)}, ttl: time.Minute}
	s := &Service{levelAuthority: fakeCache(f)}

	v1 := s.gameConfig(ctx).Version
	if v2 := s.gameConfig(ctx).Version; v2 != v1 {
		t.Fatalf("同一快照版本应稳定：%s vs %s", v1, v2)
	}

	// 后台改表：显式失效后版本必须变化。
	f.rows[0] = fakeRow(1, "B", 200)
	s.levelAuthority.invalidate()
	if v3 := s.gameConfig(ctx).Version; v3 == v1 {
		t.Fatalf("失效后版本应变，仍为 %s", v1)
	}

	// 没有显式失效时靠 TTL 兜底：重载成功也要换代次（否则记忆化会一直用旧版本）。
	v4 := s.gameConfig(ctx).Version
	f.rows[0] = fakeRow(1, "C", 300)
	s.levelAuthority.ttl = time.Millisecond
	time.Sleep(2 * time.Millisecond)
	if v5 := s.gameConfig(ctx).Version; v5 == v4 {
		t.Fatalf("TTL 过期重载后版本应变，仍为 %s", v4)
	}
}

// 冷启动读库失败退回生成器；恢复后版本必须变化，不能被记忆化钉死。
func TestGameConfigVersionRecoversAfterLoadFailure(t *testing.T) {
	ctx := context.Background()
	f := &tableAuthorityFake{
		rows:    []generatedLevelRow{fakeRow(1, "A", 100)},
		ttl:     time.Millisecond,
		loadErr: errors.New("db down"),
	}
	s := &Service{levelAuthority: fakeCache(f)}

	v1 := s.gameConfig(ctx).Version
	f.loadErr = nil
	f.rows = []generatedLevelRow{fakeRow(1, "B", 200)}
	time.Sleep(2 * time.Millisecond)
	if v2 := s.gameConfig(ctx).Version; v2 == v1 {
		t.Fatalf("读库恢复后版本应变，仍为 %s", v1)
	}
}

// 并发读 + 失效，-race 下必须没有数据竞争。
func TestGameConfigMemoConcurrent(t *testing.T) {
	ctx := context.Background()
	f := &tableAuthorityFake{rows: []generatedLevelRow{fakeRow(1, "A", 100)}, ttl: time.Minute}
	s := &Service{levelAuthority: fakeCache(f)}

	var wg sync.WaitGroup
	for i := 0; i < 8; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for j := 0; j < 20; j++ {
				_ = s.gameConfig(ctx)
			}
		}()
	}
	wg.Add(1)
	go func() {
		defer wg.Done()
		for j := 0; j < 5; j++ {
			s.levelAuthority.invalidate()
		}
	}()
	wg.Wait()
}
