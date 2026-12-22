// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"reflect"
	"strings"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// generatorWaves 把生成器的输出换算成后台读回的视图形状。
func generatorWaves(levelID int) []AdminLevelWaveView {
	gl := domain.GenerateLevel(levelID)
	out := make([]AdminLevelWaveView, len(gl.Waves))
	for i, w := range gl.Waves {
		out[i] = AdminLevelWaveView{WaveIndex: w.Index, Spawns: w.Spawns}
	}
	return out
}

// 单关重建：波次 == 生成器、wave_count 同步、玩家侧快照立刻失效、审计记前后波数。
//
// 先把某关改脏再重建：只断言「重建后等于生成器」是不够的，
// 脏数据必须真的被覆盖，且玩家侧读到的也必须是新值。
func TestAdminRebuildLevelWavesRestoresGenerator(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID := newAdminUser(t, ts)

	// 改脏：塞一条生成器绝不会产出的波次，并把最早一波的 spawns 清空。
	if _, err := ts.pool.Exec(ctx,
		`INSERT INTO level_waves (level_id, wave_index, spawns)
		 VALUES (1, 999, '[]'::jsonb) ON CONFLICT (level_id, wave_index) DO NOTHING`); err != nil {
		t.Fatalf("预置陈波次失败：%v", err)
	}
	if _, err := ts.pool.Exec(ctx,
		`UPDATE level_waves SET spawns = '[]'::jsonb
		 WHERE level_id = 1 AND wave_index = (SELECT MIN(wave_index) FROM level_waves WHERE level_id = 1)`); err != nil {
		t.Fatalf("改脏波次失败：%v", err)
	}

	// 预热玩家侧快照：缓存为空时「写后失效」的断言必然通过。
	if _, err := ts.PlayerLevel(ctx, 1); err != nil {
		t.Fatalf("预热 PlayerLevel 失败：%v", err)
	}

	var beforeCount int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM level_waves WHERE level_id = 1`).Scan(&beforeCount); err != nil {
		t.Fatalf("读重建前波数失败：%v", err)
	}

	got, err := ts.AdminRebuildLevelWaves(ctx, 1, AdminAuditCtx{AdminID: adminID, IP: "192.0.2.1"})
	if err != nil {
		t.Fatalf("单关重建失败：%v", err)
	}

	want := generatorWaves(1)
	if !reflect.DeepEqual(got, want) {
		t.Errorf("重建后的波次应逐字等于生成器：\n got %+v\nwant %+v", got, want)
	}

	// 库里不能残留 wave 999，索引必须恰好是 0..n-1。
	var stale int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM level_waves WHERE level_id = 1 AND wave_index >= $1`,
		len(want)).Scan(&stale); err != nil {
		t.Fatalf("读越界波次失败：%v", err)
	}
	if stale != 0 {
		t.Errorf("重建后不应残留越界波次，实际 %d 条", stale)
	}

	// levels.wave_count 与 level_waves 必须同数。
	var waveCount int
	if err := ts.pool.QueryRow(ctx,
		`SELECT wave_count FROM levels WHERE id = 1`).Scan(&waveCount); err != nil {
		t.Fatalf("读 wave_count 失败：%v", err)
	}
	if waveCount != len(want) {
		t.Errorf("levels.wave_count 应同步为 %d，实际 %d", len(want), waveCount)
	}

	// 玩家侧读到的必须是重建后的波次（写后失效）。
	pl, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel 失败：%v", err)
	}
	if !reflect.DeepEqual(pl.Waves, domain.GenerateLevel(1).Waves) {
		t.Errorf("玩家侧仍读到旧波次：%+v", pl.Waves)
	}

	// 审计：动作、目标、重建前后波数都要能事后还原。
	d := r74LastAuditDetail(t, ts, ctx, "rebuild_level_waves", "1")
	if gotBefore, _ := d["before_wave_count"].(float64); int(gotBefore) != beforeCount {
		t.Errorf("审计 before_wave_count 应为 %d，实际 %v", beforeCount, d["before_wave_count"])
	}
	if gotAfter, _ := d["after_wave_count"].(float64); int(gotAfter) != len(want) {
		t.Errorf("审计 after_wave_count 应为 %d，实际 %v", len(want), d["after_wave_count"])
	}
}

// 不存在的关卡必须 ErrNotFound（HTTP 404），且不能留下审计行。
func TestAdminRebuildLevelWavesUnknownLevel(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID := newAdminUser(t, ts)

	if _, err := ts.AdminRebuildLevelWaves(ctx, 999,
		AdminAuditCtx{AdminID: adminID, IP: "192.0.2.1"}); !errors.Is(err, ErrNotFound) {
		t.Fatalf("不存在的关卡应返回 ErrNotFound，实际 %v", err)
	}
	var n int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM admin_audit_logs WHERE action = 'rebuild_level_waves' AND target = '999'`).Scan(&n); err != nil {
		t.Fatalf("读审计行失败：%v", err)
	}
	if n != 0 {
		t.Errorf("失败的请求不应写审计，实际 %d 行", n)
	}
}

// 审计写失败时整单回滚：波次与 wave_count 都不能留下半截。
func TestAdminRebuildLevelWavesAuditFailureRollsBack(t *testing.T) {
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
	_, err := ts.AdminRebuildLevelWaves(ctx, 1, AdminAuditCtx{AdminID: 1, IP: "127.0.0.1"})
	ts.renameTable(t, "admin_audit_logs_bak", "admin_audit_logs")
	if err == nil {
		t.Fatal("审计写失败时整单必须失败")
	}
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
