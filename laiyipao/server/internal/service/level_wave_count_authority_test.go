// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

// levels.wave_count 与 level_waves 行数不一致时，玩家侧必须以真实波次为准。
//
// 两个后台写入口写的是同一个事实：波次抽屉（AdminUpdateLevelWaves /
// AdminRebuildLevelWaves）在事务里同步 wave_count = len(waves)，
// 而关卡编辑弹窗（AdminUpdateLevel）可以单独改「波次数」而不动波次表。
// 于是 levels.wave_count 只是一个表头，真正刷多少怪由 level_waves 决定。
//
// 表头偏小不是展示问题：结算的波次上界（domain.ValidateSettle 的
// WaveReached > gl.WaveCount）与选牌上限都读这个字段，
// 打满全波的合法战报会被判成 wave_exceeded。
func TestPlayerLevelWaveCountMatchesActualWaves(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	var waves int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM level_waves WHERE level_id = 1`).Scan(&waves); err != nil {
		t.Fatalf("读波次行数失败：%v", err)
	}
	if waves < 2 {
		t.Fatalf("第 1 关应有至少 2 波，实际 %d（种子数据异常）", waves)
	}

	// 模拟运营在关卡编辑弹窗里把「波次数」改成 1（波次表没动）。
	if _, err := ts.pool.Exec(ctx,
		`UPDATE levels SET wave_count = 1 WHERE id = 1`); err != nil {
		t.Fatalf("改 wave_count 失败：%v", err)
	}
	ts.InvalidatePlayerLevels()

	gl, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel(1) 失败：%v", err)
	}
	if got := len(gl.Waves); got != waves {
		t.Fatalf("实际波次应为 %d，实际 %d（夹具异常）", waves, got)
	}
	if gl.WaveCount != len(gl.Waves) {
		t.Errorf("玩家侧 wave_count=%d 与实际波次 %d 不一致：结算上界与 HUD 都会读这个字段",
			gl.WaveCount, len(gl.Waves))
	}

	cfg := ts.LoadGameConfig(ctx)
	if len(cfg.Levels) == 0 || cfg.Levels[0].WaveCount != waves {
		t.Errorf("/config 的关卡摘要也应与真实波次一致，实际 %+v", firstLevel(cfg.Levels))
	}
}
