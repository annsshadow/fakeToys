// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// 测试替身：把 levels / level_waves 固定成「与生成器不同」的权威值。
// 这里只检查玩家路径读的是表，不依赖本机 postgres 服务。
type tableAuthorityFake struct {
	rows        []generatedLevelRow
	wavesByID   map[int][]waveRow
	waveLoads   int
	invalidateN int
	ttl         time.Duration
	loadErr     error
}

func fakeRow(id int, name string, hp int64) generatedLevelRow {
	g := domain.GenerateLevel(id)
	g.Name = name
	g.BaseHP = hp
	// Enabled 对应 levels.enabled（NOT NULL DEFAULT TRUE）：替身必须像真实行一样
	// 显式给出，否则「零值 false」会被当成运营停用（见 playerLevelSnapshot.disabled）。
	return generatedLevelRow{GeneratedLevel: g, Enabled: true, UpdatedAt: time.Unix(0, 0)}
}

func (f *tableAuthorityFake) load(ctx context.Context) ([]generatedLevelRow, error) {
	if f.loadErr != nil {
		return nil, f.loadErr
	}
	out := make([]generatedLevelRow, len(f.rows))
	copy(out, f.rows)
	return out, nil
}

func (f *tableAuthorityFake) loadWaves(ctx context.Context) (map[int][]waveRow, error) {
	f.waveLoads++
	out := make(map[int][]waveRow, len(f.wavesByID))
	for id, rows := range f.wavesByID {
		out[id] = append([]waveRow(nil), rows...)
	}
	return out, nil
}

func (f *tableAuthorityFake) invalidate() { f.invalidateN++ }

func fakeCache(f *tableAuthorityFake) *levelAuthorityCache {
	c := newLevelAuthorityCache(f)
	c.ttl = f.ttl
	return c
}

// 性能回归（2026-12-16）：一次缓存重建只允许查一次 level_waves。
// 此前逐关查库，100 关就是 1 次 levels + 100 次 waves = 101 次往返，
// 且整段时间持有写锁，所有 /config、/levels/:id 请求排队。
func TestTableAuthorityLoadsWavesInOneQuery(t *testing.T) {
	f := &tableAuthorityFake{ttl: time.Minute}
	for id := 1; id <= 50; id++ {
		f.rows = append(f.rows, fakeRow(id, "关", 100))
	}
	cache := fakeCache(f)
	if _, err := cache.get(context.Background()); err != nil {
		t.Fatalf("get: %v", err)
	}
	if f.waveLoads != 1 {
		t.Fatalf("一次重建应只查一次 level_waves，实际 %d 次（N+1）", f.waveLoads)
	}
}

// D1 (a) 表权威：玩家的 /config 摘要必须来自 levels 表，而不是生成器。
func TestTableAuthorityLoadsPlayerLevelsFromTable(t *testing.T) {
	f := &tableAuthorityFake{
		rows: []generatedLevelRow{
			fakeRow(1, "权威关卡A", 4321),
			fakeRow(2, "权威关卡B", 8765),
		},
		ttl: time.Minute,
	}
	cache := fakeCache(f)
	levels, err := cache.summaryLevels(context.Background())
	if err != nil {
		t.Fatalf("summaryLevels: %v", err)
	}
	if len(levels) != 2 || levels[0].Name != "权威关卡A" || levels[0].BaseHP != 4321 ||
		levels[1].Name != "权威关卡B" || levels[1].BaseHP != 8765 {
		t.Fatalf("玩家摘要没有反映 levels 表：%+v", levels)
	}
}

// /levels/:id 同样必须读表，包括波次；缓存只在首次读表，内容变化后失效重建。
func TestTableAuthorityLevelDetailAndInvalidation(t *testing.T) {
	f := &tableAuthorityFake{
		rows:      []generatedLevelRow{fakeRow(1, "权威A", 4321)},
		wavesByID: map[int][]waveRow{1: {{WaveIndex: 0, Spawns: []byte(`[{"enemy_id":9,"count":2}]`)}}},
		ttl:       time.Minute,
	}
	cache := fakeCache(f)
	first, err := cache.level(context.Background(), 1)
	if err != nil {
		t.Fatalf("level: %v", err)
	}
	if first.Name != "权威A" || first.BaseHP != 4321 || len(first.Waves) != 1 {
		t.Fatalf("详情没有反映 levels/level_waves 表：%+v", first)
	}
	if f.invalidateN != 0 {
		t.Fatalf("首次加载不该额外失效缓存，实际 %d", f.invalidateN)
	}

	// 模拟后台写入：表里换值 + 显式失效后，玩家路径必须拿到新值。
	f.rows[0] = fakeRow(1, "权威A改", 9999)
	cache.invalidate()
	if f.invalidateN != 1 {
		t.Fatalf("后台写入后必须失效关卡缓存，实际 %d", f.invalidateN)
	}
	second, err := cache.level(context.Background(), 1)
	if err != nil {
		t.Fatalf("level after invalidation: %v", err)
	}
	if second.Name != "权威A改" || second.BaseHP != 9999 {
		t.Fatalf("失效后玩家详情仍是旧值：%+v", second)
	}
}

// 写入回执必须机器可读地声明对玩家生效（推翻旧的 generator/false）。
func TestTableAuthorityWriteReceiptDeclaresApplied(t *testing.T) {
	if playerAuthorityTable != "table" {
		t.Errorf("playerAuthorityTable=%q，期望 table", playerAuthorityTable)
	}
	if !tableAuthorityAppliedToPlayers {
		t.Error("表权威路线下 applied_to_players 必须为 true")
	}
}
