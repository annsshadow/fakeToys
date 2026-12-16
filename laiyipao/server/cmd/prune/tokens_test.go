// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package main

// 过期登录令牌清理的数据库集成测试。
//
// 判据：
//   - 迁移 00038 的 (expires_at) 索引存在（批量删除靠它线性推进）；
//   - dry-run 只统计，令牌一行都不动；
//   - apply 只删已过期的行，未过期的令牌原样保留；
//   - 小 batch 也把多批删干净（循环而不是只删一批）。

import (
	"bytes"
	"context"
	"fmt"
	"io"
	"testing"
	"time"
)

func TestParseOptsExpiredTokens(t *testing.T) {
	o, err := parseOptsTo([]string{"--days", "30", "--expired-tokens"}, io.Discard)
	if err != nil {
		t.Fatalf("解析失败：%v", err)
	}
	if !o.ExpiredTokens {
		t.Fatal("--expired-tokens 应解析为 true")
	}
}

func TestPruneExpiredTokens(t *testing.T) {
	db := openPruneScratchDB(t)
	ctx := context.Background()

	// 迁移 00038：没有索引，批量删除每批都要全表扫。
	for _, idx := range []string{"idx_refresh_tokens_expires", "idx_admin_tokens_expires"} {
		var n int
		if err := db.Pool.QueryRow(ctx,
			`SELECT COUNT(*) FROM pg_indexes WHERE indexname = $1`, idx).Scan(&n); err != nil {
			t.Fatalf("查询索引 %s 失败：%v", idx, err)
		}
		if n != 1 {
			t.Fatalf("缺少迁移 00038 建的索引 %s", idx)
		}
	}

	// 令牌表有外键，先造真实主体。
	var uid, aid int64
	if err := db.Pool.QueryRow(ctx,
		`INSERT INTO users (guest_token, nickname, is_guest, last_login_at)
		 VALUES ($1, $2, TRUE, now()) RETURNING id`,
		fmt.Sprintf("prune_token_%d", time.Now().UnixNano()), "令牌清理测试").Scan(&uid); err != nil {
		t.Fatalf("插入用户失败：%v", err)
	}
	if err := db.Pool.QueryRow(ctx,
		`INSERT INTO admin_users (username, password_hash) VALUES ($1, 'x') RETURNING id`,
		fmt.Sprintf("prune-token-admin-%d", time.Now().UnixNano())).Scan(&aid); err != nil {
		t.Fatalf("插入管理员失败：%v", err)
	}

	// 从干净状态开始（种子与其它测试可能留下令牌）。
	for _, table := range []string{"refresh_tokens", "admin_tokens"} {
		if _, err := db.Pool.Exec(ctx, `DELETE FROM `+table); err != nil {
			t.Fatalf("清空 %s 失败：%v", table, err)
		}
	}

	expired := time.Now().Add(-time.Hour)
	valid := time.Now().Add(time.Hour)
	insert := func(q string, args ...any) {
		t.Helper()
		if _, err := db.Pool.Exec(ctx, q, args...); err != nil {
			t.Fatalf("插入令牌失败：%v", err)
		}
	}
	// 每张表多条过期行（batch=2 时能走到第二批）+ 一条有效行。
	for i := 0; i < 3; i++ {
		insert(`INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)`,
			uid, fmt.Sprintf("expired-refresh-%d", i), expired)
	}
	insert(`INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)`,
		uid, "valid-refresh", valid)
	for i := 0; i < 3; i++ {
		insert(`INSERT INTO admin_tokens (admin_id, token_hash, expires_at) VALUES ($1, $2, $3)`,
			aid, fmt.Sprintf("expired-admin-%d", i), expired)
	}
	insert(`INSERT INTO admin_tokens (admin_id, token_hash, expires_at) VALUES ($1, $2, $3)`,
		aid, "valid-admin", valid)

	// dry-run：只统计不删。Days 取很大值，避免顺带清理其它白名单表。
	var out bytes.Buffer
	if err := run(ctx, db, opts{Days: 100000, Batch: 2, ExpiredTokens: true}, &out); err != nil {
		t.Fatalf("dry-run 失败：%v", err)
	}
	if got := countTable(t, db, "refresh_tokens"); got != 4 {
		t.Fatalf("dry-run 不应删除，refresh_tokens 仍有 %d 行", got)
	}
	if got := countTable(t, db, "admin_tokens"); got != 4 {
		t.Fatalf("dry-run 不应删除，admin_tokens 仍有 %d 行", got)
	}

	// apply：过期行删干净，有效行留下。
	out.Reset()
	if err := run(ctx, db, opts{Days: 100000, Batch: 2, ExpiredTokens: true, Apply: true}, &out); err != nil {
		t.Fatalf("apply 失败：%v", err)
	}
	for _, tc := range []struct{ table, want string }{
		{"refresh_tokens", "valid-refresh"},
		{"admin_tokens", "valid-admin"},
	} {
		if got := countTable(t, db, tc.table); got != 1 {
			t.Fatalf("%s 应只剩 1 行，实际 %d", tc.table, got)
		}
		var hash string
		if err := db.Pool.QueryRow(ctx, `SELECT token_hash FROM `+tc.table).Scan(&hash); err != nil {
			t.Fatalf("读取 %s 失败：%v", tc.table, err)
		}
		if hash != tc.want {
			t.Fatalf("%s 应保留 %q，实际 %q", tc.table, tc.want, hash)
		}
	}

	// 再跑一次：幂等，0 行可删。
	if err := run(ctx, db, opts{Days: 100000, Batch: 2, ExpiredTokens: true, Apply: true}, &out); err != nil {
		t.Fatalf("重复 apply 失败：%v", err)
	}
}
