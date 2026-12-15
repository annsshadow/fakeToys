// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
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
