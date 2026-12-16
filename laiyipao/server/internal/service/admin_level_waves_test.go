// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

func waveSpawns(enemyID, count int) []domain.Spawn {
	return []domain.Spawn{{EnemyID: enemyID, Count: count, Interval: 1000, Delay: 100}}
}

// 写入成功后：整关替换、wave_count 同步、玩家侧快照立刻失效。
func TestAdminUpdateLevelWavesReplacesAndSyncsWaveCount(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	waves := []AdminLevelWaveView{
		{WaveIndex: 0, Spawns: waveSpawns(1, 2)},
		{WaveIndex: 1, Spawns: waveSpawns(2, 3)},
	}
	got, err := ts.AdminUpdateLevelWaves(ctx, 1, waves)
	if err != nil {
		t.Fatalf("更新波次失败：%v", err)
	}
	if len(got) != 2 {
		t.Fatalf("应读回 2 波，实际 %d", len(got))
	}
	if got[1].WaveIndex != 1 || got[1].Spawns[0].EnemyID != 2 || got[1].Spawns[0].Count != 3 {
		t.Errorf("第 2 波读回不一致：%+v", got[1])
	}

	var waveCount int
	if err := ts.pool.QueryRow(ctx,
		`SELECT wave_count FROM levels WHERE id = 1`).Scan(&waveCount); err != nil {
		t.Fatalf("读 wave_count 失败：%v", err)
	}
	if waveCount != 2 {
		t.Errorf("level_waves 2 波，levels.wave_count 必须同步为 2，实际 %d", waveCount)
	}

	// D1 表权威 + 写后失效：玩家侧下一次读必须是新编排。
	gl, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel 失败：%v", err)
	}
	if len(gl.Waves) != 2 || gl.Waves[1].Spawns[0].EnemyID != 2 {
		t.Errorf("玩家侧仍读到旧波次：%+v", gl.Waves)
	}
}

// 校验失败必须整单拒绝，且库里一行都不动。
func TestAdminUpdateLevelWavesRejectsInvalidInput(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	var before int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM level_waves WHERE level_id = 1`).Scan(&before); err != nil {
		t.Fatalf("读波次行数失败：%v", err)
	}

	cases := []struct {
		name  string
		waves []AdminLevelWaveView
	}{
		{"空波次", nil},
		{"索引不从 0 开始", []AdminLevelWaveView{{WaveIndex: 1, Spawns: waveSpawns(1, 1)}}},
		{"索引空洞", []AdminLevelWaveView{
			{WaveIndex: 0, Spawns: waveSpawns(1, 1)},
			{WaveIndex: 2, Spawns: waveSpawns(1, 1)},
		}},
		{"无刷怪", []AdminLevelWaveView{{WaveIndex: 0, Spawns: nil}}},
		{"敌人不存在", []AdminLevelWaveView{{WaveIndex: 0, Spawns: waveSpawns(999999, 1)}}},
		{"数量为 0", []AdminLevelWaveView{{WaveIndex: 0, Spawns: waveSpawns(1, 0)}}},
		{"负间隔", []AdminLevelWaveView{{WaveIndex: 0,
			Spawns: []domain.Spawn{{EnemyID: 1, Count: 1, Interval: -1}}}}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			_, err := ts.AdminUpdateLevelWaves(ctx, 1, tc.waves)
			if !errors.Is(err, ErrBadInput) {
				t.Fatalf("应返回 ErrBadInput，实际 %v", err)
			}
		})
	}

	var after int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM level_waves WHERE level_id = 1`).Scan(&after); err != nil {
		t.Fatalf("读波次行数失败：%v", err)
	}
	if after != before {
		t.Errorf("被拒的请求不应改库：%d → %d", before, after)
	}
}

func TestAdminUpdateLevelWavesUnknownLevel(t *testing.T) {
	ts := openScratchService(t)
	_, err := ts.AdminUpdateLevelWaves(context.Background(), 999,
		[]AdminLevelWaveView{{WaveIndex: 0, Spawns: waveSpawns(1, 1)}})
	if !errors.Is(err, ErrNotFound) {
		t.Fatalf("不存在的关卡应返回 ErrNotFound，实际 %v", err)
	}
}
