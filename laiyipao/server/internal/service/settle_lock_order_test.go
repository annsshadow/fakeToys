// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 结算的加锁顺序：user_wallets 必须排在 user_tasks 之后。
//
// # 为什么
//
// 结算事务（SettleBattle）里的顺序是：
//
//	battle_tokens → user_wallets（发掉落）→ user_progress → level_stars
//	→ user_tasks（bumpTasks）→ battle_records
//
// 而领奖/签到事务是反的：
//
//	user_tasks（UPDATE claimed_at / bump）→ user_wallets（发奖励）
//
// 两条路径并发（玩家一边打完一局、一边领任务奖励）就是 ABBA：
// 结算持钱包等任务行，领奖持任务行等钱包 → PostgreSQL 报 40P01，
// 两边各收一个 500。锁序是纯结构问题，不需要真的撞上才叫缺陷。
//
// # 判据（本用例）
//
// 用一个阻塞事务持住那条 user_tasks 行，然后跑**真实的** SettleBattle：
// 它必然停在那行上。此刻检查它的后端有没有已经持有 user_wallets 的行锁
// —— 有就说明「持钱包等任务行」，锁序反了。
//
// 不用「真的制造一次死锁」当判据：那依赖两个等待者的排队先后，
// 会变成有时红有时绿的探测器。锁持有关系是确定的。

import (
	"context"
	"fmt"
	"testing"
	"time"
)

// blockedBackendPID 等到本库上出现一个等待其它事务的后端，返回它的 pid。
//
// 看 transactionid 而不是「某张表上的未授予 tuple 锁」：实测等待方的
// tuple 锁是 granted=true（已排进行锁队列），真正未授予的是它对面事务的
// transactionid 锁。
func blockedBackendPID(t *testing.T, ctx context.Context, ts *testService, timeout time.Duration) int {
	t.Helper()
	deadline := time.Now().Add(timeout)
	for {
		var pid int
		err := ts.pool.QueryRow(ctx, `
			SELECT l.pid
			  FROM pg_locks l
			  JOIN pg_stat_activity a ON a.pid = l.pid
			 WHERE l.locktype = 'transactionid'
			   AND NOT l.granted
			   AND a.datname = current_database()
			 ORDER BY l.pid LIMIT 1`).Scan(&pid)
		if err == nil {
			return pid
		}
		if time.Now().After(deadline) {
			t.Fatalf("超时 %s：没有任何后端在等待其它事务", timeout)
		}
		time.Sleep(10 * time.Millisecond)
	}
}

// TestSettleDoesNotHoldWalletLockWhileWaitingForTaskRow 钉住结算的锁序。
func TestSettleDoesNotHoldWalletLockWhileWaitingForTaskRow(t *testing.T) {
	// 锁等待预算放宽：本用例要观察「正在等」的那一刻，
	// 2s 的默认 lock_timeout 会让等待过早结束。
	t.Setenv("DB_LOCK_TIMEOUT", "30s")
	ts := openTestService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

	var taskID int
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM tasks WHERE enabled AND scope = 'daily' AND metric = 'kills' ORDER BY id LIMIT 1`).
		Scan(&taskID); err != nil {
		t.Fatalf("找不到 kills 日常任务：%v", err)
	}
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")
	ts.exec(t, `INSERT INTO user_tasks (user_id, task_id, task_date, progress)
		VALUES ($1,$2,$3,0) ON CONFLICT DO NOTHING`, uid, taskID, today)

	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}

	// 阻塞者：持住那条 user_tasks 行，让结算停在 bumpTasks 上。
	blocker, err := ts.pool.Begin(ctx)
	if err != nil {
		t.Fatalf("开阻塞事务失败：%v", err)
	}
	defer blocker.Rollback(ctx)
	var one int
	if err := blocker.QueryRow(ctx,
		`SELECT 1 FROM user_tasks WHERE user_id=$1 AND task_id=$2 AND task_date=$3 FOR UPDATE`,
		uid, taskID, today).Scan(&one); err != nil {
		t.Fatalf("锁定任务行失败：%v", err)
	}

	settleErr := make(chan error, 1)
	go func() {
		_, err := ts.SettleBattle(ctx, uid, tp.TokenID, loseSettleInput())
		settleErr <- err
	}()

	pid := blockedBackendPID(t, ctx, ts, 30*time.Second)
	var holdsWallet bool
	if err := ts.pool.QueryRow(ctx, `
		SELECT EXISTS (SELECT 1 FROM pg_locks
		                WHERE pid = $1 AND relation = 'user_wallets'::regclass AND granted)`,
		pid).Scan(&holdsWallet); err != nil {
		t.Fatalf("查询钱包锁失败：%v", err)
	}

	if err := blocker.Rollback(ctx); err != nil {
		t.Fatalf("释放阻塞事务失败：%v", err)
	}
	select {
	case err := <-settleErr:
		if err != nil {
			t.Fatalf("结算失败：%v", err)
		}
	case <-time.After(60 * time.Second):
		t.Fatal("结算未在 60s 内结束")
	}

	if holdsWallet {
		t.Fatalf("结算在等 user_tasks 行锁时已持有 user_wallets 行锁（pid=%d）：\n"+
			"  结算锁序：user_wallets → user_tasks\n"+
			"  领奖/签到：user_tasks → user_wallets\n"+
			"两者并发即 ABBA 死锁（40P01 → 双 500）。钱包应在 user_tasks 之后加锁。", pid)
	}
	_ = fmt.Sprint()
}
