// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"strings"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

func waveSpawns(enemyID, count int) []domain.Spawn {
	return []domain.Spawn{{EnemyID: enemyID, Count: count, Interval: 1000, Delay: 100}}
}

func manyWaves(n int) []AdminLevelWaveView {
	out := make([]AdminLevelWaveView, n)
	for i := range out {
		out[i] = AdminLevelWaveView{WaveIndex: i, Spawns: waveSpawns(1, 1)}
	}
	return out
}

// 写入成功后：整关替换、wave_count 同步、玩家侧快照立刻失效。
func TestAdminUpdateLevelWavesReplacesAndSyncsWaveCount(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// 先预热玩家侧快照：缓存为空时，「写后失效」的断言必然通过，
	// 删掉 InvalidatePlayerLevels 测试也不会红（t19 复核 F1）。
	if _, err := ts.PlayerLevel(ctx, 1); err != nil {
		t.Fatalf("预热 PlayerLevel 失败：%v", err)
	}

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
		{"超过 50 波", manyWaves(51)},
		{"数量超上限", []AdminLevelWaveView{{WaveIndex: 0, Spawns: waveSpawns(1, 1001)}}},
		{"间隔超上限", []AdminLevelWaveView{{WaveIndex: 0,
			Spawns: []domain.Spawn{{EnemyID: 1, Count: 1, Interval: 60001}}}}},
		{"延迟超上限", []AdminLevelWaveView{{WaveIndex: 0,
			Spawns: []domain.Spawn{{EnemyID: 1, Count: 1, Delay: 600001}}}}},
		{"负延迟", []AdminLevelWaveView{{WaveIndex: 0,
			Spawns: []domain.Spawn{{EnemyID: 1, Count: 1, Delay: -1}}}}},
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

// 审计写失败时整单回滚：波次与 wave_count 都不能留下半截。
func TestAdminUpdateLevelWavesAuditFailureRollsBack(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	var wavesBefore, waveCountBefore int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM level_waves WHERE level_id = 1`).Scan(&wavesBefore); err != nil {
		t.Fatalf("读波次行数失败：%v", err)
	}
	if err := ts.pool.QueryRow(ctx,
		`SELECT wave_count FROM levels WHERE id = 1`).Scan(&waveCountBefore); err != nil {
		t.Fatalf("读 wave_count 失败：%v", err)
	}

	ts.renameTable(t, "admin_audit_logs", "admin_audit_logs_bak")
	_, err := ts.AdminUpdateLevelWaves(ctx, 1,
		[]AdminLevelWaveView{{WaveIndex: 0, Spawns: waveSpawns(1, 1)}},
		AdminAuditCtx{AdminID: 1, IP: "127.0.0.1"})
	ts.renameTable(t, "admin_audit_logs_bak", "admin_audit_logs")
	if err == nil {
		t.Fatal("审计写失败时整单必须失败")
	}
	// 只断言 err != nil 不够：Tx 的提交回滚兜底也会返回错误，
	// 吞掉 AuditTx 的原始错误仍会 PASS。必须点名失败原因。
	if !strings.Contains(err.Error(), "admin_audit_logs") {
		t.Errorf("错误应点名审计写失败（admin_audit_logs），实际：%v", err)
	}

	var wavesAfter, waveCountAfter int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM level_waves WHERE level_id = 1`).Scan(&wavesAfter); err != nil {
		t.Fatalf("读波次行数失败：%v", err)
	}
	if err := ts.pool.QueryRow(ctx,
		`SELECT wave_count FROM levels WHERE id = 1`).Scan(&waveCountAfter); err != nil {
		t.Fatalf("读 wave_count 失败：%v", err)
	}
	if wavesAfter != wavesBefore || waveCountAfter != waveCountBefore {
		t.Errorf("审计失败必须整单回滚：波次 %d→%d，wave_count %d→%d",
			wavesBefore, wavesAfter, waveCountBefore, waveCountAfter)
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
