// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t67：AdminUserDetail 的并发补充段与主行快照的一致性。
//
// 主行快照（1) 用户行 + 1b) 验真计数）在同一个 REPEATABLE READ 只读事务里完成。
// 其余段继续走池并发，但其中两段会**重读主行已经有的同一事实**：
//   - 2) 钱包段重读 user_wallets → 与 User.Coin/Gem 重复；
//   - 9) 防线段 JOIN users → 与 User.Nickname 重复。
//
// 两次读之间发生扣费/发放/改名时，同一个 200 响应里就会出现两套互相矛盾的值。
// 下面的 tracer 在「用户行查询」结束后用另一条连接改表并提交，精确制造这个窗口：
// 旧实现（无锚点校正）会红，新实现以主行快照为准。
package service

import (
	"context"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
)

// adminDetailAnchorHook 在用户行查询结束后执行一条改表语句（只执行一次）。
type adminDetailAnchorHook struct {
	dsn  string
	sql  string
	args []any
	once sync.Once
	done chan error
}

type adminDetailAnchorKey struct{}

func (tr *adminDetailAnchorHook) TraceQueryStart(ctx context.Context, _ *pgx.Conn, data pgx.TraceQueryStartData) context.Context {
	// pgx.QueryRow 走 Query 路径，SQL 在 start 时可拿到；用用户行查询的特征列打标。
	if strings.Contains(data.SQL, "u.created_at, u.last_login_at") {
		return context.WithValue(ctx, adminDetailAnchorKey{}, true)
	}
	return ctx
}

func (tr *adminDetailAnchorHook) TraceQueryEnd(ctx context.Context, _ *pgx.Conn, _ pgx.TraceQueryEndData) {
	if ctx.Value(adminDetailAnchorKey{}) != true {
		return
	}
	tr.once.Do(func() {
		cctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		conn, err := pgx.Connect(cctx, tr.dsn)
		if err != nil {
			tr.done <- err
			return
		}
		defer conn.Close(cctx)
		_, err = conn.Exec(cctx, tr.sql, tr.args...)
		tr.done <- err
	})
}

// TestAdminUserDetailWalletMatchesUserRow：并发扣费/发放不得让同一个响应里的
// user.coin/gem 与 wallet.coin/gem 分叉。
func TestAdminUserDetailWalletMatchesUserRow(t *testing.T) {
	dsn := packageTestDSN()
	if dsn == "" {
		t.Skip("需要 TEST_DATABASE_URL 以建立并发改表的独立连接")
	}
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"coin": 100, "gem": 7})

	tr := &adminDetailAnchorHook{
		dsn:  dsn,
		sql:  `UPDATE user_wallets SET coin = coin + 500, gem = gem + 3 WHERE user_id = $1`,
		args: []any{uid},
		done: make(chan error, 1),
	}
	probe := openTracedService(t, dsn, tr)

	d, err := probe.AdminUserDetail(ctx, uid)
	if herr := <-tr.done; herr != nil {
		t.Fatalf("并发改钱包失败：%v", herr)
	}
	if err != nil {
		t.Fatalf("读玩家详情失败：%v", err)
	}
	if d.Wallet["coin"] != d.User.Coin || d.Wallet["gem"] != d.User.Gem {
		t.Errorf("同一响应里钱包段与用户行不一致：user=%d/%d wallet=%d/%d —— t67 回归",
			d.User.Coin, d.User.Gem, d.Wallet["coin"], d.Wallet["gem"])
	}
}

// TestAdminUserDetailDefenseOwnerMatchesUserRow：并发改名不得让同一个响应里的
// defense.owner_name 与 user.nickname 分叉。
func TestAdminUserDetailDefenseOwnerMatchesUserRow(t *testing.T) {
	dsn := packageTestDSN()
	if dsn == "" {
		t.Skip("需要 TEST_DATABASE_URL 以建立并发改表的独立连接")
	}
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.exec(t, `INSERT INTO defenses (owner_id, snapshot, snapshot_hash) VALUES ($1, '{}', '')`, uid)

	tr := &adminDetailAnchorHook{
		dsn:  dsn,
		sql:  `UPDATE users SET nickname = nickname || '-并发改名' WHERE id = $1`,
		args: []any{uid},
		done: make(chan error, 1),
	}
	probe := openTracedService(t, dsn, tr)

	d, err := probe.AdminUserDetail(ctx, uid)
	if herr := <-tr.done; herr != nil {
		t.Fatalf("并发改名失败：%v", herr)
	}
	if err != nil {
		t.Fatalf("读玩家详情失败：%v", err)
	}
	if d.Defense == nil {
		t.Fatal("有防线时详情应返回 defense")
	}
	if d.Defense.OwnerName != d.User.Nickname {
		t.Errorf("同一响应里防线段昵称与用户行不一致：user=%q defense=%q —— t67 回归",
			d.User.Nickname, d.Defense.OwnerName)
	}
}
