// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 战斗效率趋势的**服务端路径**（不是纯聚合函数）：
// MeBattleEfficiency / AdminBattleEfficiency 走同一条 queryBattleEfficiency SQL，
// 只是 me 多一个 user_id 过滤。纯聚合已有 battle_efficiency_test.go 覆盖，
// 这里钉住「SQL 真的把窗口内、该用户的战报聚合对了」。
//
// 判据用精确值而不是「大于 0」：分母/窗口/过滤任一处漂移都会让数字变，
// 而「大于 0」在全部漂移下都成立。

import (
	"context"
	"fmt"
	"testing"
)

func TestMeAndAdminBattleEfficiencyAggregateRealBattles(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	// 3 场：shots 600 / hits 200 / heat 60 / leaked 6 / duration 120000。
	for _, r := range []struct {
		level, shots, hits, heat, leaked, dur int
	}{
		{1, 100, 40, 10, 1, 30000},
		{2, 200, 100, 20, 2, 40000},
		{3, 300, 60, 30, 3, 50000},
	} {
		ts.exec(t, `INSERT INTO battle_records
			(user_id, level_id, result, shots, hits, heat_max, leaked, duration_ms, replay_hash)
			VALUES ($1,$2,'win',$3,$4,$5,$6,$7,$8)`,
			uid, r.level, r.shots, r.hits, r.heat, r.leaked, r.dur, fmt.Sprintf("eff_%d", r.level))
	}

	me, err := ts.MeBattleEfficiency(ctx, uid)
	if err != nil {
		t.Fatalf("MeBattleEfficiency 失败：%v", err)
	}
	if me.Battles != 3 || me.Shots != 600 || me.Hits != 200 {
		t.Errorf("聚合不对：battles=%d shots=%d hits=%d，期望 3/600/200", me.Battles, me.Shots, me.Hits)
	}
	if me.AccuracyPct != r20AccuracyPct(200, 600) {
		t.Errorf("命中率 = %v，期望 %v", me.AccuracyPct, r20AccuracyPct(200, 600))
	}
	if me.AvgHeatMax != 20 || me.LeakedPerBattle != 2 || me.AvgDurationMs != 40000 {
		t.Errorf("均值不对：heat=%v leaked=%v dur=%v，期望 20/2/40000",
			me.AvgHeatMax, me.LeakedPerBattle, me.AvgDurationMs)
	}
	if me.WindowDays != 30 || len(me.Buckets) == 0 {
		t.Errorf("窗口/日桶缺失：days=%d buckets=%d", me.WindowDays, len(me.Buckets))
	}
	// 窗口内应只有今天一个桶（夹具刚写入），且它的计数就是这 3 场。
	if len(me.Buckets) != 1 || me.Buckets[0].Battles != 3 {
		t.Errorf("日桶 = %+v，期望只有一个桶且 battles=3", me.Buckets)
	}

	// 全平台口径：同一聚合、无 user 过滤，至少包含上面这 3 场。
	all, err := ts.AdminBattleEfficiency(ctx)
	if err != nil {
		t.Fatalf("AdminBattleEfficiency 失败：%v", err)
	}
	if all.Battles < 3 || all.Shots < 600 || all.Hits < 200 {
		t.Errorf("全平台聚合小于该用户的贡献：battles=%d shots=%d hits=%d", all.Battles, all.Shots, all.Hits)
	}
}
