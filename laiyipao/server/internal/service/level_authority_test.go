// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"reflect"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// D1（2026-12-15 产品拍板 (a) 表权威）的端到端验收：
// 后台改 levels 表后，玩家侧 /levels/:id 与 /config.levels[] 必须反映新值，
// 且同一 Service 实例上立即生效（写后失效），不靠 TTL 等待。
func TestLevelTableIsPlayerSource(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	const wantHP = 987654
	const wantName = "D1表权威调参关卡"
	if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{
		"base_hp": wantHP, "name": wantName,
	}); err != nil {
		t.Fatalf("写入覆盖值失败：%v", err)
	}

	// 玩家详情必须读回表里的值（旧的生成器是 1000 / 边境哨站 · 1）。
	gl, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel(1) 失败：%v", err)
	}
	if gl.BaseHP != int64(wantHP) || gl.Name != wantName {
		t.Errorf("/levels/1 没有反映 levels 表：base_hp=%d name=%q", gl.BaseHP, gl.Name)
	}

	cfg := ts.LoadGameConfig(ctx)
	if len(cfg.Levels) == 0 || cfg.Levels[0].ID != 1 ||
		cfg.Levels[0].BaseHP != int64(wantHP) || cfg.Levels[0].Name != wantName {
		t.Errorf("/config.levels[1] 没有反映 levels 表：%+v", firstLevel(cfg.Levels))
	}
	generated := domain.GenerateLevel(1)
	if generated.BaseHP == wantHP && generated.Name == wantName {
		t.Error("生成器不该被测试写脏——表权威要求玩家读表而非纯函数")
	}
}

func firstLevel(levels []domain.LevelSummary) domain.LevelSummary {
	if len(levels) == 0 {
		return domain.LevelSummary{}
	}
	return levels[0]
}

// D1 写入回执的机器可读声明必须与旧的「不影响玩家」相反。
func TestAdminUpdateLevelDeclaresAppliedToPlayers(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	row, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"name": "D1回执声明"})
	if err != nil {
		t.Fatalf("AdminUpdateLevel 失败：%v", err)
	}
	if got := row.AppliedToPlayers; got != true {
		t.Errorf("回执必须声明 applied_to_players=true（表权威），实际 %v", got)
	}
	if got := row.PlayerAuthority; got != "table" {
		t.Errorf("回执必须声明 player_authority=\"table\"，实际 %v", got)
	}
}

// R9（审计 2026-12-15-001）：后台保存的 override 数值字段必须全部到达玩家侧。
//
// 数据层 level_authority.go:59-61 的 SELECT 已含 base_hp/difficulty/energy_cost/
// star_targets/terrain_config（wave_count 由 TestPlayerLevelWaveCountMatchesActualWaves
// 单独覆盖：以真实波次数为准），load() 从表里 Scan 这些值，生成器只补表里没有的
// 派生字段。这条断言把「AdminUpdateLevel → levels 表 → 缓存快照 → PlayerLevel
// (/levels/:id) 与 summaryLevels (/config.levels[])」整条链钉死：任何一个环节
// 退回生成器都会让 override 值丢失，测试即红。
//
// 反证：把 level_authority.go 的 load() 改成用生成器覆盖表值 → 本测试 RED；
// 还原后 GREEN。证明断言咬住的是「override 真生效」而非恰好相等。
func TestLevelOverrideNumericFieldsReachPlayer(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	wantStars := []int64{111, 222, 333}
	wantTerrain := []domain.TerrainPlacement{
		{Kind: "oil_drum", X: 100, Y: 200, Param: 30},
	}
	// AdminUpdateLevel 契约：JSON 数组在 Go 直调里解码成 []any of float64，
	// 元素为 map[string]any（见 stats.go:1617-1666 的形状校验）。
	patch := map[string]any{
		"base_hp":        float64(765432),
		"difficulty":     float64(4321),
		"energy_cost":    float64(17),
		"star_targets":   []any{float64(111), float64(222), float64(333)},
		"terrain_config": []any{map[string]any{"kind": "oil_drum", "x": float64(100), "y": float64(200), "param": float64(30)}},
	}
	if _, err := ts.AdminUpdateLevel(ctx, 1, patch); err != nil {
		t.Fatalf("AdminUpdateLevel 写 override 失败：%v", err)
	}

	// 玩家详情：/levels/:id 与开战同源（levelAuthority.level）。
	gl, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel(1) 失败：%v", err)
	}
	if gl.BaseHP != 765432 {
		t.Errorf("PlayerLevel base_hp=%d，期望 override 765432", gl.BaseHP)
	}
	if gl.Difficulty != 4321 {
		t.Errorf("PlayerLevel difficulty=%d，期望 override 4321", gl.Difficulty)
	}
	if gl.EnergyCost != 17 {
		t.Errorf("PlayerLevel energy_cost=%d，期望 override 17", gl.EnergyCost)
	}
	if !reflect.DeepEqual(gl.StarTargets, wantStars) {
		t.Errorf("PlayerLevel star_targets=%v，期望 %v", gl.StarTargets, wantStars)
	}
	if !reflect.DeepEqual(gl.Terrain, wantTerrain) {
		t.Errorf("PlayerLevel terrain=%v，期望 %v", gl.Terrain, wantTerrain)
	}

	// 配置下发：/config.levels[] 的摘要（summaryLevels）。
	cfg := ts.LoadGameConfig(ctx)
	if len(cfg.Levels) == 0 || cfg.Levels[0].ID != 1 {
		t.Fatalf("/config 缺第 1 关：%+v", firstLevel(cfg.Levels))
	}
	sum := cfg.Levels[0]
	if sum.BaseHP != 765432 || sum.Difficulty != 4321 || sum.EnergyCost != 17 {
		t.Errorf("/config.levels[1] 数值未反映 override：%+v", sum)
	}
	if !reflect.DeepEqual(sum.StarTargets, wantStars) {
		t.Errorf("/config.levels[1] star_targets=%v，期望 %v", sum.StarTargets, wantStars)
	}

	// 反证前提：生成器默认值必须与 override 全不同，否则断言可能因撞值假绿。
	gen := domain.GenerateLevel(1)
	if gen.BaseHP == 765432 || gen.Difficulty == 4321 || gen.EnergyCost == 17 {
		t.Fatalf("生成器默认值与 override 撞值，测试失去鉴别力：%+v", gen)
	}
}
