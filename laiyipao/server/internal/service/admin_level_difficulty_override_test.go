// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

// t913：difficulty 的后台可写闭环。
//
// 链路：AdminUpdateLevel（stats.go 的白名单）→ 事务内 UPDATE levels → 写后失效
// → PlayerLevel（/levels/:id）与 LoadGameConfig（/config.levels[]）读到新值。
//
// 与 TestLevelOverrideNumericFieldsReachPlayer 的分工：
//   - 那个用例一次写五个字段，钉的是「每个 override 字段都能到达玩家」；
//   - 它**没有预热**玩家侧快照。缓存为空时，即使删掉 InvalidatePlayerLevels
//     断言也会绿 —— 「写后失效」这一步实际上没被咬住。
//
// 这里先读一次把快照灌满，再改 difficulty，专门盯失效那一步；并连改两次，
// 确认第二次也不是「首读恰好穿透」。
func TestAdminDifficultyOverrideReachesPlayerAfterCacheWarm(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	const first, second = 4321, 8765

	// 预热：此刻快照里是种子写入的默认难度。
	pre, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("预热 PlayerLevel(1) 失败：%v", err)
	}
	// 反证前提：默认值与目标值必须不同，否则断言可能因撞值假绿。
	if pre.Difficulty == first || pre.Difficulty == second {
		t.Fatalf("默认 difficulty=%d 与目标值撞值，测试失去鉴别力", pre.Difficulty)
	}

	// 第一次改：写后回执与玩家侧都必须立刻是新值。
	row, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"difficulty": float64(first)})
	if err != nil {
		t.Fatalf("AdminUpdateLevel(difficulty=%d) 失败：%v", first, err)
	}
	if row.Difficulty != first {
		t.Errorf("写后回执 difficulty=%d，期望 %d", row.Difficulty, first)
	}
	gl, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel(1) 失败：%v", err)
	}
	if gl.Difficulty != first {
		t.Errorf("PlayerLevel difficulty=%d，期望 %d（写后未失效缓存？）", gl.Difficulty, first)
	}
	cfg := ts.LoadGameConfig(ctx)
	if len(cfg.Levels) == 0 || cfg.Levels[0].ID != 1 {
		t.Fatalf("/config 缺第 1 关：%+v", firstLevel(cfg.Levels))
	}
	if got := cfg.Levels[0].Difficulty; got != first {
		t.Errorf("/config.levels[1] difficulty=%d，期望 %d", got, first)
	}

	// 第二次改：每次写都必须失效，而不是第一次恰好未命中缓存。
	if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"difficulty": float64(second)}); err != nil {
		t.Fatalf("AdminUpdateLevel(difficulty=%d) 失败：%v", second, err)
	}
	gl2, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel(1) 第二次失败：%v", err)
	}
	if gl2.Difficulty != second {
		t.Errorf("第二次改后 PlayerLevel difficulty=%d，期望 %d", gl2.Difficulty, second)
	}
}
