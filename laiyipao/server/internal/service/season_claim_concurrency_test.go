// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
)

// TestConcurrentClaimSeasonTaskOnlyOnce 钉住「赛季任务并发领取」这条此前没有
// 专门覆盖的路径（t633 审计）。
//
// 已有的 TestConcurrentClaimTaskOnlyOnce 用的是 daily 任务；赛季任务多经过两步：
//   - seasonWindow/seasonsForTx 解析当前赛季并校验 task.season_id == season.ID；
//   - taskPeriodStart 对 season scope 返回赛季首日，而非当前业务日。
//
// 若有人把赛季任务的 task_date 写回当前日、或让赛季归属校验在并发下失效，
// 条件 UPDATE 的幂等键就会分裂、奖励可被重复发放。本用例让 20 个请求同时打
// 同一个赛季任务的 claim，断言恰好成功 1 次、金币只加一份奖励。
//
// 反证：去掉 ClaimTask 里条件 UPDATE 的 RowsAffected 守卫后本用例转红。
func TestConcurrentClaimSeasonTaskOnlyOnce(t *testing.T) {
	ts := openTestService(t)
	withSeasonEnabled(t, ts)
	seedSeason(t, ts, 9001, "claim-conc")
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	const rewardCoin int64 = 500
	ts.exec(t, `INSERT INTO tasks (id, code, name, scope, target, metric, reward, enabled, season_id)
		VALUES (9001, 'season_claim_conc', '赛季并发领取', 'season', 1, 'kills', '{"coin": 500}', true, 9001)`)
	ts.tasksCache.flush()

	// 进度累加到赛季首日那一行，与 ClaimTask 的 taskPeriodStart(season) 同口径。
	if err := ts.DB.Tx(ctx, func(tx pgx.Tx) error {
		return ts.bumpTasks(ctx, tx, uid, map[string]int64{"kills": 1}, time.Now())
	}); err != nil {
		t.Fatalf("bumpTasks: %v", err)
	}
	var taskDate time.Time
	if err := ts.pool.QueryRow(ctx,
		`SELECT task_date FROM user_tasks WHERE user_id = $1 AND task_id = 9001`,
		uid).Scan(&taskDate); err != nil {
		t.Fatalf("读 user_tasks: %v", err)
	}
	if taskDate.Format("2006-01-02") != seasonDay(time.Now()).Format("2006-01-02") {
		t.Fatalf("task_date = %v，期望赛季首日", taskDate)
	}

	before := ts.wallet(t, ctx, uid)
	const workers = 20
	ok, errs, peak := runParallel(workers, func(int) error {
		_, err := ts.ClaimTask(ctx, uid, 9001)
		return err
	})
	mustOverlap(t, peak, workers)

	if ok != 1 {
		t.Fatalf("赛季任务并发领取成功 %d 次，应恰好 1 次 —— 奖励被重复发放。错误样本：%v",
			ok, errs[:min(3, len(errs))])
	}
	after := ts.wallet(t, ctx, uid)
	if after.Coin-before.Coin != rewardCoin {
		t.Fatalf("金币增量 = %d，期望恰好 %d（一次赛季任务奖励）", after.Coin-before.Coin, rewardCoin)
	}
	t.Logf("赛季任务并发领取：成功 %d 次，金币 %d → %d（增量 %d）",
		ok, before.Coin, after.Coin, after.Coin-before.Coin)
}
