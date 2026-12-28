// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"os"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/store"
)

// adminDetailDeleteTracer 在「用户行查询(A)」结束后，用**另一条连接**同步
// 删除该用户的验真数据，制造 A 与验真统计(1b)之间的并发窗口。
//
// F2 的旧实现里 A 与 1b 是两条独立的单语句事务（READ COMMITTED，各拍各的
// 快照）：A 见用户存在 → 本 tracer 删除验真数据并提交 → B 在新快照上算出
// 0/0 → 详情返回自相矛盾的 200（用户行在、验真却是 0/0）。
//
// 新实现把 A/B 包进同一 REPEATABLE READ 只读事务：快照在 A 的第一条语句
// 建立，B 仍在该快照上 → 看不到删除 → 验真计数仍是删除前的 2/1。
//
// TraceQueryStart 用 SQL 文本识别「用户行查询」并打标；TraceQueryEnd 对该
// 查询同步等待删除完成（sync.Once），确保 B 一定在删除提交后才执行。
type adminDetailDeleteTracer struct {
	dsn     string
	userID  int64
	once    sync.Once
	deleted chan error
}

func (tr *adminDetailDeleteTracer) TraceQueryStart(ctx context.Context, _ *pgx.Conn, data pgx.TraceQueryStartData) context.Context {
	// pgx.QueryRow 走 Query 路径，SQL 在 start 时可拿到。
	if strings.Contains(data.SQL, "u.created_at, u.last_login_at") {
		return context.WithValue(ctx, adminDetailDeleteKey{}, true)
	}
	return ctx
}

type adminDetailDeleteKey struct{}

func (tr *adminDetailDeleteTracer) TraceQueryEnd(ctx context.Context, _ *pgx.Conn, _ pgx.TraceQueryEndData) {
	if ctx.Value(adminDetailDeleteKey{}) != true {
		return
	}
	tr.once.Do(func() {
		cctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		conn, err := pgx.Connect(cctx, tr.dsn)
		if err != nil {
			tr.deleted <- err
			return
		}
		defer conn.Close(cctx)
		// replay_verifications 是引用方，删它不会违反外键。
		_, err = conn.Exec(cctx, `
			DELETE FROM replay_verifications rv
			USING battle_records br
			WHERE rv.battle_id = br.id AND br.user_id = $1`, tr.userID)
		tr.deleted <- err
	})
}

// openTracedService 在与 openTestService 相同的库上建一个带 tracer 的 Service。
func openTracedService(t *testing.T, dsn string, tr pgx.QueryTracer) *testService {
	t.Helper()
	pc, err := pgxpool.ParseConfig(dsn)
	if err != nil {
		t.Fatalf("解析 DSN 失败：%v", err)
	}
	pc.ConnConfig.Tracer = tr
	pc.MaxConns = 4
	pc.MinConns = 1
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	pool, err := pgxpool.NewWithConfig(ctx, pc)
	if err != nil {
		t.Fatalf("建带 tracer 的池失败：%v", err)
	}
	db := &store.DB{Pool: store.WrapPool(pool, 0)}
	t.Cleanup(db.Close)
	cfg := config.Load()
	cfg.DatabaseURL = dsn
	return &testService{Service: New(db, cfg), db: db}
}

// packageTestDSN 与 openTestService 选库逻辑一致（共用库优先，退化到 TEST_DATABASE_URL）。
func packageTestDSN() string {
	if packageDSN != "" {
		return packageDSN
	}
	return os.Getenv("TEST_DATABASE_URL")
}

// setupVerifiedUser 造一个用户：打一局 + 验真两次（一匹配一不匹配）。
func setupVerifiedUser(t *testing.T, ts *testService, ctx context.Context) int64 {
	t.Helper()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})
	// 验真要求非空哈希（verify.go 新增空值拒绝），这里用真哈希的结算上报。
	in, tp, err := ts.realHashSettle(t, ctx, uid, 1)
	if err != nil {
		t.Fatalf("realHashSettle 失败：%v", err)
	}
	if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, in); err != nil {
		t.Fatalf("结算失败：%v", err)
	}
	var battleID int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM battle_records WHERE user_id=$1 ORDER BY id DESC LIMIT 1`, uid).Scan(&battleID); err != nil {
		t.Fatalf("读战报失败：%v", err)
	}
	if _, err := ts.VerifyReplay(ctx, uid, battleID, in.ReplayHash); err != nil {
		t.Fatalf("匹配验真失败：%v", err)
	}
	if _, err := ts.VerifyReplay(ctx, uid, battleID, "ffffffffffffffff"); err != nil {
		t.Fatalf("不匹配验真失败：%v", err)
	}
	return uid
}

// TestAdminUserDetailSnapshotConsistency 钉住 F2 的基础语义：
// 正常用户的验真统计正确、不存在的用户如实 ErrNotFound（→404），不退化成 0/0。
func TestAdminUserDetailSnapshotConsistency(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := setupVerifiedUser(t, ts, ctx)

	d, err := ts.AdminUserDetail(ctx, uid)
	if err != nil {
		t.Fatalf("读玩家详情失败：%v", err)
	}
	if d.User.VerifyChecked != 2 || d.User.VerifyMismatched != 1 {
		t.Errorf("验真统计错误：checked=%d mismatched=%d，期望 2/1",
			d.User.VerifyChecked, d.User.VerifyMismatched)
	}
	if _, err := ts.AdminUserDetail(ctx, 999_999_999); !errors.Is(err, ErrNotFound) {
		t.Errorf("不存在的用户应返回 ErrNotFound，实际 %v", err)
	}
}

// TestAdminUserDetailConcurrentDeleteSnapshot 是 F2 的「证伪旧实现」用例：
// 在 A 与 1b 之间并发删除验真数据。旧实现返回矛盾的 200（验真 0/0），
// 新实现凭借同一快照仍返回删除前的 2/1。
//
// Red（旧实现）：A 见用户存在 → tracer 删验真 → B 见 0/0 → 200 自相矛盾。
// Green（新实现）：A/B 同一 REPEATABLE READ 快照 → B 仍见 2/1。
func TestAdminUserDetailConcurrentDeleteSnapshot(t *testing.T) {
	dsn := packageTestDSN()
	if dsn == "" {
		t.Skip("需要 TEST_DATABASE_URL 以建立并发删除的独立连接")
	}
	ts := openTestService(t)
	ctx := context.Background()
	uid := setupVerifiedUser(t, ts, ctx)

	tr := &adminDetailDeleteTracer{
		dsn:     dsn,
		userID:  uid,
		deleted: make(chan error, 1),
	}
	probe := openTracedService(t, dsn, tr)

	d, err := probe.AdminUserDetail(ctx, uid)
	if derr := <-tr.deleted; derr != nil {
		t.Fatalf("并发删除失败：%v", derr)
	}
	if err != nil {
		t.Fatalf("并发删除下详情失败：%v", err)
	}
	// 旧实现会给 0/0（B 看到删除后的行）；新实现同一快照仍是 2/1。
	if d.User.VerifyChecked != 2 || d.User.VerifyMismatched != 1 {
		t.Errorf("并发删除下验真统计应仍为 2/1（同一快照），实际 %d/%d —— F2 回归",
			d.User.VerifyChecked, d.User.VerifyMismatched)
	}
}
