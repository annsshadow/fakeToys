// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// C1：Logout 与封禁（AdminSetUserStatus）在 users ↔ refresh_tokens 上按相反顺序
// 取行锁，构成 ABBA 死锁。本用例不靠概率：用 pgx 的 QueryTracer 在 Logout 的第一条
// 语句**完成之后**插进封禁那条路径，并在封禁已经拿到 users 行锁时才放 Logout 继续。
//
//  - 修复前：Logout 先锁 refresh_tokens；封禁先锁 users、再等 refresh_tokens；
//    Logout 接着等 users ⇒ 环，PostgreSQL 报 40P01 deadlock detected。
//  - 修复后：Logout 也先锁 users；封禁的第一条 UPDATE users 被挡在门外，
//    钩子等到超时后放行，Logout 走完，封禁再走 ⇒ 两边都成功。
//
// 需要可用的测试库（openTestService，无库时 Skip）。

import (
	"context"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/laiyipao/server/internal/store"
)

type logoutMarker struct{}
type banMarker struct{}

// matchedQueryKey 把「这条语句的 SQL 命中了 match」带进 TraceQueryEnd
// （TraceQueryEndData 不带 SQL，只有 TraceQueryStartData 带）。
type matchedQueryKey struct{}

// firstStatementTracer 在带 marker 的上下文里，等第一条**匹配 match** 的语句
// 完成后执行一次 after。匹配 SQL 而不是「第一条」：pgx 连 BEGIN 也会走 tracer，
// 按第一条触发会让钩子在真锁语句之前就返回，用例就失去确定性。
type firstStatementTracer struct {
	marker any
	match  func(sql string) bool
	once   sync.Once
	after  func()
}

func (t *firstStatementTracer) TraceQueryStart(ctx context.Context, _ *pgx.Conn, data pgx.TraceQueryStartData) context.Context {
	if ctx.Value(t.marker) == nil || !t.match(data.SQL) {
		return ctx
	}
	return context.WithValue(ctx, matchedQueryKey{}, true)
}

func (t *firstStatementTracer) TraceQueryEnd(ctx context.Context, _ *pgx.Conn, _ pgx.TraceQueryEndData) {
	if ctx.Value(matchedQueryKey{}) == nil {
		return
	}
	t.once.Do(t.after)
}

// hasSQL 返回「SQL 含这些片段之一」的匹配器。
func hasSQL(fragments ...string) func(string) bool {
	return func(sql string) bool {
		for _, fragment := range fragments {
			if strings.Contains(sql, fragment) {
				return true
			}
		}
		return false
	}
}

// serviceOnTracedPool 在同一份库上再建一只带 tracer 的 Service（独立连接池）。
func serviceOnTracedPool(t *testing.T, ts *testService, tracer pgx.QueryTracer) *Service {
	t.Helper()
	dsn := ts.db.Pool.Raw().Config().ConnString()
	poolCfg, err := pgxpool.ParseConfig(dsn)
	if err != nil {
		t.Fatalf("解析测试库 DSN：%v", err)
	}
	poolCfg.MaxConns = 4
	poolCfg.MinConns = 1
	poolCfg.ConnConfig.Tracer = tracer
	pool, err := pgxpool.NewWithConfig(context.Background(), poolCfg)
	if err != nil {
		t.Fatalf("建带 tracer 的连接池：%v", err)
	}
	t.Cleanup(pool.Close)
	return New(&store.DB{Pool: store.WrapPool(pool, 0)}, *ts.Cfg())
}

func TestLogoutAndAdminBanDoNotDeadlock(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	banFirstDone := make(chan struct{})
	banTracer := &firstStatementTracer{
		marker: banMarker{},
		match:  hasSQL("UPDATE users"),
		after:  func() { close(banFirstDone) },
	}
	banSvc := serviceOnTracedPool(t, ts, banTracer)

	var (
		banErr  error
		banDone = make(chan struct{})
	)
	logoutTracer := &firstStatementTracer{
		marker: logoutMarker{},
		// 两条取锁语句：修复前是 refresh_tokens 的 UPDATE，修复后是 users 的
		// SELECT ... FOR UPDATE。谁先出现就是谁先拿到锁。
		match: hasSQL("UPDATE refresh_tokens", "FOR UPDATE"),
		after: func() {
			// Logout 的第一条语句已经拿到它那把行锁；现在让封禁路径进场。
			go func() {
				defer close(banDone)
				_, banErr = banSvc.AdminSetUserStatus(
					context.WithValue(context.Background(), banMarker{}, true), uid, true, "t310")
			}()
			// 等封禁走出第一条语句（拿到 users 行锁）。修复后它会被 Logout 挡住，
			// 等到超时即可；这段等待只影响用例时长，不影响判决。
			select {
			case <-banFirstDone:
			case <-time.After(3 * time.Second):
			}
		},
	}
	logoutSvc := serviceOnTracedPool(t, ts, logoutTracer)

	logoutDone := make(chan error, 1)
	go func() {
		logoutDone <- func() error {
			_, err := logoutSvc.Logout(
				context.WithValue(context.Background(), logoutMarker{}, true), uid)
			return err
		}()
	}()

	var logoutErr error
	select {
	case logoutErr = <-logoutDone:
	case <-time.After(20 * time.Second):
		t.Fatal("Logout 20s 未返回（死锁没被检出？）")
	}
	select {
	case <-banDone:
	case <-time.After(20 * time.Second):
		t.Fatal("封禁路径 20s 未返回（死锁没被检出？）")
	}

	if logoutErr != nil {
		t.Logf("Logout 返回：%v", logoutErr)
	}
	if banErr != nil {
		t.Logf("AdminSetUserStatus 返回：%v", banErr)
	}
	for _, err := range []error{logoutErr, banErr} {
		if err != nil && strings.Contains(err.Error(), "deadlock detected") {
			t.Fatalf("Logout 与封禁 ABBA 死锁：%v", err)
		}
	}
	if logoutErr != nil || banErr != nil {
		t.Fatalf("并发路径不应失败：logout=%v ban=%v", logoutErr, banErr)
	}
}
