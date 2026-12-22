// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// 本文件钉住 t184 的两类缺陷（t190）：
//
//	W3/W4  level_stars.stars / best_score 写入未做胜利门控 ——
//	       失败局分数达标也会永久抬高星级，选关页把没通的关显示成「已通关」
//	       （stage.vue cleared = starOf > 0）。
//	M-2    失败局推进任务 max_stage 指标（成就「抵达第 N 关」）。

type levelStarRow struct {
	Stars    int
	Best     int64
	Clears   int
	MinPower int64
}

func readLevelStar(t *testing.T, ts *testService, uid int64, level int) (levelStarRow, bool) {
	t.Helper()
	var row levelStarRow
	err := ts.pool.QueryRow(context.Background(),
		`SELECT stars, best_score, clears, min_power_clear
		   FROM level_stars WHERE user_id = $1 AND level_id = $2`, uid, level).
		Scan(&row.Stars, &row.Best, &row.Clears, &row.MinPower)
	if err != nil {
		return levelStarRow{}, false
	}
	return row, true
}

// settleOne 打一局并结算。win=false 用失败输入，win=true 用满击杀胜利输入。
func settleOne(t *testing.T, ts *testService, ctx context.Context, uid int64, level int, win bool, score int64) SettleResp {
	t.Helper()
	tp, err := ts.StartBattle(ctx, uid, level)
	if err != nil {
		t.Fatalf("开局失败（第 %d 关）：%v", level, err)
	}
	gl := domain.GenerateLevel(level)
	in := loseSettleInput()
	in.DurationMs = 600000 // 避免时长额度裁剪分数
	in.Score = score
	if win {
		in.Result = "win"
		in.Kills = domain.MaxKillsFor(gl)
	}
	resp, err := ts.SettleBattle(ctx, uid, tp.TokenID, in)
	if err != nil {
		t.Fatalf("结算失败（win=%t）：%v", win, err)
	}
	return resp
}

// TestSettleLossDoesNotRaiseLevelStars 是 t184 W3/W4 的 RED 用例。
//
// 旧实现无条件 GREATEST，失败局会把 stars/best_score 抬高；
// 新实现失败局不写，行保持不变或不存在。
func TestSettleLossDoesNotRaiseLevelStars(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 400})
	gl := domain.GenerateLevel(1)
	targets := gl.StarTargets

	// P0：没打过这一关，失败局不得新建星级行。
	settleOne(t, ts, ctx, uid, 1, false, int64(targets[len(targets)-1]-1))
	if row, ok := readLevelStar(t, ts, uid, 1); ok {
		t.Errorf("失败局不得新建星级行：%+v", row)
	}

	// P1：先真胜利一局拿到 1 星（score 达到第 1 个门槛）。
	settleOne(t, ts, ctx, uid, 1, true, int64(targets[0]))
	before, ok := readLevelStar(t, ts, uid, 1)
	if !ok || before.Clears != 1 {
		t.Fatalf("胜利后应有星级行且 clears=1：%+v ok=%t", before, ok)
	}

	// 失败局且分数够 3 星：stars / best_score 都不得抬高。
	settleOne(t, ts, ctx, uid, 1, false, int64(targets[len(targets)-1]-1))
	after, ok := readLevelStar(t, ts, uid, 1)
	if !ok {
		t.Fatalf("失败局不应删除已有星级行")
	}
	if after.Stars != before.Stars {
		t.Errorf("失败局不得抬高 level_stars.stars：旧 %d → 新 %d", before.Stars, after.Stars)
	}
	if after.Best != before.Best {
		t.Errorf("失败局不得抬高 level_stars.best_score：旧 %d → 新 %d", before.Best, after.Best)
	}
	if after.Clears != before.Clears || after.MinPower != before.MinPower {
		t.Errorf("失败局不得改 clears/min_power_clear：旧 %+v → 新 %+v", before, after)
	}
}

// TestSettleWinLevelStarsMatrix 是正向不变量（卡片 II）：
// 胜利局维持 GREATEST / clears+1 / min_power LEAST，且 max_stage 与任务进度只在首胜推进。
func TestSettleWinLevelStarsMatrix(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 400})
	gl := domain.GenerateLevel(1)
	targets := gl.StarTargets

	// 首胜 2 星（score 达到第 2 个门槛）。
	resp1 := settleOne(t, ts, ctx, uid, 1, true, int64(targets[1]))
	r1, ok := readLevelStar(t, ts, uid, 1)
	if !ok || r1.Stars != 2 || r1.Clears != 1 {
		t.Fatalf("首胜 2 星后：%+v ok=%t", r1, ok)
	}
	if resp1.NewMaxStage != 1 {
		t.Errorf("首胜 NewMaxStage 应为 1，实际 %d", resp1.NewMaxStage)
	}

	// 重打旧关胜利：分数低 → stars/best 不降，clears+1，max_stage 不变。
	resp2 := settleOne(t, ts, ctx, uid, 1, true, int64(targets[0]))
	r2, _ := readLevelStar(t, ts, uid, 1)
	if r2.Stars != 2 {
		t.Errorf("重打胜利不得降星：2 → %d", r2.Stars)
	}
	if r2.Best != r1.Best {
		t.Errorf("重打胜利 best_score 应保持 %d，实际 %d", r1.Best, r2.Best)
	}
	if r2.Clears != 2 {
		t.Errorf("重打胜利 clears 应 +1（2），实际 %d", r2.Clears)
	}
	if r2.MinPower == 0 || (r1.MinPower > 0 && r2.MinPower > r1.MinPower) {
		t.Errorf("min_power_clear 应取更小值：旧 %d → 新 %d", r1.MinPower, r2.MinPower)
	}
	if resp2.NewMaxStage != 1 {
		t.Errorf("重打旧关 NewMaxStage 应保持 1，实际 %d", resp2.NewMaxStage)
	}
	// 任务 max_stage 是 GREATEST：重打更低的关不得改变进度。
	var ach int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COALESCE(MAX(ut.progress), 0) FROM user_tasks ut JOIN tasks t ON t.id = ut.task_id
		  WHERE ut.user_id = $1 AND t.code = 'ach_reach_20'`, uid).Scan(&ach); err != nil || ach != 1 {
		t.Errorf("重打旧关不得改变成就 max_stage 进度（应仍为 1）：%d, %v", ach, err)
	}
}

// TestSettleLossDoesNotBumpMaxStage 补 t184 断言 2/3/7/8：
// 失败局不推进成就 max_stage、不推进 user_progress.max_stage、
// 不增加日/周 clears 任务。
func TestSettleLossDoesNotBumpMaxStage(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 400})

	// 先胜第 1 关：max_stage=1，ach_reach_20 进度=1。
	settleOne(t, ts, ctx, uid, 1, true, 1500)

	readMaxStage := func() int {
		var v int
		if err := ts.pool.QueryRow(ctx, `SELECT max_stage FROM user_progress WHERE user_id=$1`, uid).Scan(&v); err != nil {
			t.Fatalf("读 max_stage 失败：%v", err)
		}
		return v
	}
	readAch := func(code string) int {
		var v int
		if err := ts.pool.QueryRow(ctx,
			`SELECT COALESCE(MAX(ut.progress), 0) FROM user_tasks ut JOIN tasks t ON t.id = ut.task_id
			  WHERE ut.user_id = $1 AND t.code = $2`, uid, code).Scan(&v); err != nil {
			t.Fatalf("读成就 %s 失败：%v", code, err)
		}
		return v
	}
	readClearsTask := func() int {
		var v int
		if err := ts.pool.QueryRow(ctx,
			`SELECT COALESCE(MAX(ut.progress), 0) FROM user_tasks ut JOIN tasks t ON t.id = ut.task_id
			  WHERE ut.user_id = $1 AND t.metric = 'clears' AND t.scope IN ('daily','weekly')`, uid).Scan(&v); err != nil {
			t.Fatalf("读 clears 任务失败：%v", err)
		}
		return v
	}

	if got := readMaxStage(); got != 1 {
		t.Fatalf("首胜后 max_stage 应为 1，实际 %d", got)
	}
	achBefore := readAch("ach_reach_20")
	if achBefore == 0 {
		t.Fatalf("ach_reach_20 关联不到进度行，下面的断言会空洞通过")
	}
	clearsBefore := readClearsTask()

	// 把进度放到第 19 关，再在第 20 关故意失败：
	// 旧实现会 bump max_stage=20 → 直接完成「抵达第 20 关」。
	ts.exec(t, `UPDATE user_progress SET max_stage = 19 WHERE user_id = $1`, uid)
	resp := settleOne(t, ts, ctx, uid, 20, false, 1500)

	if got := readMaxStage(); got != 19 {
		t.Errorf("失败局不得推进 user_progress.max_stage：旧 19 → 新 %d", got)
	}
	if resp.NewMaxStage != 19 {
		t.Errorf("失败局响应 NewMaxStage 应为 19，实际 %d", resp.NewMaxStage)
	}
	if got := readAch("ach_reach_20"); got != achBefore {
		t.Errorf("失败局不得推进成就 max_stage 进度：ach_reach_20 旧 %d → 新 %d", achBefore, got)
	}
	if got := readClearsTask(); got != clearsBefore {
		t.Errorf("失败局不得增加日/周 clears 任务：旧 %d → 新 %d", clearsBefore, got)
	}
}
