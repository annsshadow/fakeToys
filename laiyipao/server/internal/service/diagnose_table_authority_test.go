// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"strings"
	"testing"
)

// R663：卡关诊断必须用玩家真正打的关卡（levels 表），不能再用生成器。
//
// 旧码 Diagnose 里是 domain.CachedLevel(levelID)：运营把第 1 关改成 4 只怪后，
// 玩家打了 3 只，诊断却说「推进 7%」（按生成器 39 只算），把正常进度说成卡关；
// 表权威之后应该是 75%。
func TestDiagnoseUsesTableAuthority(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	// 新号礼包自带 1 焰 / 4 冰 / 7 电；装上 3 种元素，
	// 让诊断走到「元素覆盖足够」的分支，只剩推进百分比可区分。
	if _, err := ts.SaveLoadout(ctx, uid, SaveLoadoutInput{SkillIDs: []int{4, 0, 7, 1}}); err != nil {
		t.Fatalf("装配技能失败：%v", err)
	}

	// 表：第 1 关只有一波 4 只。
	const tableTotal = 4
	if _, err := ts.db.Pool.Exec(ctx,
		`DELETE FROM level_waves WHERE level_id = 1 AND wave_index <> 1`); err != nil {
		t.Fatalf("删多余波次失败：%v", err)
	}
	if _, err := ts.db.Pool.Exec(ctx,
		`UPDATE level_waves SET spawns = '[{"enemy_id":1,"count":4,"interval":1000,"delay":0}]'::jsonb
		 WHERE level_id = 1 AND wave_index = 1`); err != nil {
		t.Fatalf("改波次失败：%v", err)
	}

	// 打一局失败：loseSettleInput 的 kills=3。
	// 本关被改成只有 1 波：玩家侧 wave_count 以真实波次为准，选牌最多 1 项。
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})
	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	in := loseSettleInput()
	in.CardPicks = []int{0}
	if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, in); err != nil {
		t.Fatalf("结算失败：%v", err)
	}

	d, err := ts.Diagnose(ctx, uid, 1, 1)
	if err != nil {
		t.Fatalf("诊断失败：%v", err)
	}
	wantPct := 3 * 100 / tableTotal // kills=3 / 4
	if !strings.Contains(d.Detail, "75%") {
		t.Errorf("诊断应按表权威算推进百分比：3/%d = %d%%，实际 Detail=%q（旧码按生成器 39 只算成 7%%）",
			tableTotal, wantPct, d.Detail)
	}
}
