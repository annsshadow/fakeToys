// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"sync"
	"testing"
	"time"
)

// TestAdminUserDetailConcurrentRequestsDoNotExhaustPool 覆盖 t304 第四轮审计 C2。
//
// 缺陷形状：AdminUserDetail 一次请求里并发跑 9 段查询，每段各占一条池连接；
// 默认池只有 DB_MAX_CONNS=10。两个后台详情并发就能把池占满，在
// DB_ACQUIRE_TIMEOUT 后返回 503，并把玩家请求挤到排队。
//
// 复现方式（确定性，不靠机器快慢）：
//   - 把 acquire 上限压到 100ms；
//   - 用一条独立事务锁住三张**只被并发段读取**的表，让对应段的查询阻塞并
//     **继续持有连接**（注意不能锁 replay_verifications：快照事务的验真计数也读它，
//     锁了会让两条请求在快照阶段就串行等锁，掩盖并发段的问题）。
//
// 旧实现（无并发上限）：两条请求的 18 段抢 3 条可用连接（池 4 条，锁事务占 1），
// 等到 100ms 上限后 acquire 超时。加并发上限后：单请求最多占「池的一半减一」条，
// 两条请求最多 2 条，不会排队。
func TestAdminUserDetailConcurrentRequestsDoNotExhaustPool(t *testing.T) {
	// 必须在 openTestService 的 config.Load() 之前设置：池的 acquire 上限在
	// store.Open 时就固化到 Pool 包装里了。
	t.Setenv("DB_ACQUIRE_TIMEOUT", "100ms")
	ts := openTestService(t) // DBMaxConns=4 / DBMinConns=1；无库时 Skip
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()

	userID := ts.newUser(t, ctx)

	lockTx, err := ts.pool.Begin(ctx)
	if err != nil {
		t.Fatalf("开锁事务失败：%v", err)
	}
	defer func() { _ = lockTx.Rollback(context.Background()) }()
	if _, err := lockTx.Exec(ctx,
		`LOCK TABLE wallet_flows, admin_audit_logs, user_equipment IN ACCESS EXCLUSIVE MODE`); err != nil {
		t.Fatalf("锁表失败：%v", err)
	}
	// 夹具自检：锁必须真的生效，否则本用例会退化成「什么都没测」。
	probeCtx, probeCancel := context.WithTimeout(ctx, 50*time.Millisecond)
	var probe int
	probeErr := ts.pool.QueryRow(probeCtx, `SELECT COUNT(*) FROM wallet_flows`).Scan(&probe)
	probeCancel()
	if probeErr == nil {
		t.Fatal("锁未生效：wallet_flows 查询没有被阻塞，本用例已失去意义")
	}

	var wg sync.WaitGroup
	errs := make([]error, 2)
	start := make(chan struct{})
	for i := range errs {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			<-start
			_, errs[i] = ts.AdminUserDetail(ctx, userID)
		}(i)
	}
	close(start)
	// 持锁 400ms > acquire 上限 100ms：旧实现必然在锁释放前超时。
	time.Sleep(400 * time.Millisecond)
	if err := lockTx.Rollback(ctx); err != nil {
		t.Fatalf("释放锁失败：%v", err)
	}
	wg.Wait()

	for i, err := range errs {
		if err != nil {
			t.Fatalf("并发详情请求 %d 失败（旧实现是 acquire 超时）：%v", i, err)
		}
	}
}
