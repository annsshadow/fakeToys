// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// admin_write_idem_t92_test.go：后台资金发放与防线删除在重复 / 并发请求下的副作用。
//
// t92 结论：发资源在带同一个 Idempotency-Key 时只落一笔（串行重放与并发抢占都只执行一次）；
// 防线删除本身幂等（第二次 ErrNotFound），审计与删除同事务、只记一次。
// 无键的 legacy 路径保持 R86 契约（老客户端零影响），不在此断言成「正确」。

import (
	"context"
	"errors"
	"strconv"
	"sync"
	"testing"
)

func TestAdminGrantCurrencyIdemConcurrentCreditsOnce(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID, _, _ := ts.newAdminFixture(t, "t92grant", 1)
	audit := AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"}
	uid := ts.newUser(t, ctx)
	before := ts.wallet(t, ctx, uid).Coin
	key := r96Key("t92-concurrent")
	hash := HashRequestBody([]byte("t92-concurrent"))

	var wg sync.WaitGroup
	errs := make([]error, 2)
	replayed := make([]bool, 2)
	for i := 0; i < 2; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			_, replayed[i], errs[i] = ts.AdminGrantCurrencyIdem(ctx, uid, "coin", 100, key, hash, audit)
		}(i)
	}
	wg.Wait()

	for i, err := range errs {
		if err != nil {
			t.Fatalf("并发请求 %d 失败：%v", i, err)
		}
	}
	if replayed[0] == replayed[1] {
		t.Fatalf("应恰好一个执行、一个重放，实际 replayed=%v", replayed)
	}
	if got := ts.wallet(t, ctx, uid).Coin - before; got != 100 {
		t.Errorf("并发同键发放应只加 100，实际 +%d", got)
	}
	if n := ts.countFlowsByReason(t, ctx, uid, "admin_grant"); n != 1 {
		t.Errorf("钱包流水应 1 条，实际 %d", n)
	}
	if n := ts.scalar(t, ctx, `SELECT COUNT(*) FROM admin_audit_logs WHERE action = 'grant_currency' AND target = $1`, strconv.FormatInt(uid, 10)); n != 1 {
		t.Errorf("发放审计应 1 条，实际 %d", n)
	}
}

func TestAdminDeleteDefenseDuplicateHasSingleSideEffect(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID, _, _ := ts.newAdminFixture(t, "t92del", 1)
	audit := AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"}
	uid := ts.newUser(t, ctx)
	dv, err := ts.SaveDefense(ctx, uid, SaveDefenseInput{Name: "t92 防线", Skills: []int{1}})
	if err != nil {
		t.Fatalf("造防线失败：%v", err)
	}
	if err := ts.AdminDeleteDefense(ctx, dv.ID, audit); err != nil {
		t.Fatalf("第一次删除失败：%v", err)
	}
	if err := ts.AdminDeleteDefense(ctx, dv.ID, audit); !errors.Is(err, ErrNotFound) {
		t.Errorf("第二次删除应 ErrNotFound，实际 %v", err)
	}
	if n := ts.scalar(t, ctx, `SELECT COUNT(*) FROM admin_audit_logs WHERE action = 'delete_defense' AND target = $1`, strconv.FormatInt(dv.ID, 10)); n != 1 {
		t.Errorf("删除审计应 1 条，实际 %d", n)
	}
}

func TestAdminDeleteDefenseConcurrentHasSingleSideEffect(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID, _, _ := ts.newAdminFixture(t, "t92delc", 1)
	audit := AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"}
	uid := ts.newUser(t, ctx)
	dv, err := ts.SaveDefense(ctx, uid, SaveDefenseInput{Name: "t92 并发防线", Skills: []int{1}})
	if err != nil {
		t.Fatalf("造防线失败：%v", err)
	}
	var wg sync.WaitGroup
	errs := make([]error, 2)
	for i := 0; i < 2; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			errs[i] = ts.AdminDeleteDefense(ctx, dv.ID, audit)
		}(i)
	}
	wg.Wait()
	ok, notFound := 0, 0
	for _, err := range errs {
		switch {
		case err == nil:
			ok++
		case errors.Is(err, ErrNotFound):
			notFound++
		default:
			t.Fatalf("并发删除出现意外错误：%v", err)
		}
	}
	if ok != 1 || notFound != 1 {
		t.Errorf("并发删除应恰好一成一 NotFound，实际 ok=%d notFound=%d（errs=%v）", ok, notFound, errs)
	}
	if n := ts.scalar(t, ctx, `SELECT COUNT(*) FROM admin_audit_logs WHERE action = 'delete_defense' AND target = $1`, strconv.FormatInt(dv.ID, 10)); n != 1 {
		t.Errorf("删除审计应 1 条，实际 %d", n)
	}
}
