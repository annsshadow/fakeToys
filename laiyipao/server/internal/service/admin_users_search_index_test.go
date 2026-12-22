// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 第 410 轮：后台玩家搜索的索引闭环（迁移 00042）。
//
// AdminListUsers / AdminExportUsers 的关键词条件是一条 OR：
//
//	($1 = '' OR u.nickname ILIKE $2 ESCAPE '\' OR u.id::text = $1)
//
// 只给 nickname 建 trigram 索引是**无效**的：OR 的 `id::text` 一支没有索引，
// 优化器无法只对另一支用 GIN，整条谓词退化成 Seq Scan。必须两个索引都在，
// 才能走 BitmapOr 把两路位图并起来。
//
// 判据用「事务内 SET LOCAL enable_seqscan=off 强制走索引」而非「默认计划必走
// 索引」：pg_trgm 对短词的选择性估算偏高（实测命中 3 行却估 203 行），
// 小数据上优化器即便有索引也可能选 Seq Scan —— 这是代价估算波动，不是索引
// 无效。强制 off 后能走 BitmapOr 且两路都命中，才证明索引定义有效可用；
// 删掉索引后即使强制也只剩 Seq Scan，证明这条断言可证伪。
//
//   - MigrationAndPlan：迁移建了两个索引 + 强制下真实 OR 查询命中两路（GREEN）；
//   - WithoutIndexesSeqScan：删两个索引后强制下仍退化 Seq Scan（RED 对照）。

import (
	"context"
	"strconv"
	"strings"
	"testing"

	"github.com/jackc/pgx/v5"
)

// realSearchSQL 与 stats.go 的 AdminListUsers COUNT 查询同形（kw / pattern / dateFrom）。
const realSearchSQL = `SELECT count(*) FROM users u
	WHERE ($1 = '' OR u.nickname ILIKE $2 ESCAPE '\'::char OR u.id::text = $1)
	  AND ($3::timestamptz IS NULL OR u.created_at >= $3)`

// forcedSearchPlan 在事务内 SET LOCAL enable_seqscan=off 后跑 EXPLAIN，返回计划文本。
// 用事务而非池级 SET，避免污染共用池的其它连接。
func forcedSearchPlan(t *testing.T, ts *testService, ctx context.Context, kw, pattern string) string {
	t.Helper()
	var plan string
	err := ts.DB.Tx(ctx, func(tx pgx.Tx) error {
		if _, err := tx.Exec(ctx, `SET LOCAL enable_seqscan = off`); err != nil {
			return err
		}
		plan = explainWithArgs(t, tx, ctx, realSearchSQL, kw, pattern, nil)
		return nil
	})
	if err != nil {
		t.Fatalf("强制索引计划事务失败：%v", err)
	}
	return plan
}

// seedUsersForSearchIndexTest 造 1 万行，1% 昵称含稀有词 Q7Z9。
func seedUsersForSearchIndexTest(t *testing.T, ts *testService, tag string) {
	t.Helper()
	ts.exec(t, `
		INSERT INTO users (guest_token, nickname, is_guest)
		SELECT $1 || '_' || g,
		       CASE WHEN g % 100 = 0 THEN 'Q7Z9_' || g ELSE 'normal_' || g END,
		       true
		FROM generate_series(1, 10000) g`, tag)
	ts.exec(t, `ANALYZE users`)
}

// TestAdminUsersSearchIndexes_MigrationAndPlan 是 GREEN 主断言：
// 迁移建了两个索引，且强制下真实 OR 查询必须同时命中两路（BitmapOr）。
// 删掉 00042、或只建 nickname 一个索引，这里必红。
func TestAdminUsersSearchIndexes_MigrationAndPlan(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// 判据 1：迁移确实建了两个索引（缺一即红）。
	var idxCount int
	if err := ts.pool.QueryRow(ctx, `
		SELECT count(*) FROM pg_indexes
		WHERE tablename = 'users'
		  AND indexname IN ('idx_users_nickname_trgm', 'idx_users_id_text')`,
	).Scan(&idxCount); err != nil {
		t.Fatalf("查 pg_indexes 失败：%v", err)
	}
	if idxCount != 2 {
		t.Fatalf("迁移 00042 应建 idx_users_nickname_trgm 与 idx_users_id_text 两个索引，实际 %d", idxCount)
	}

	// 判据 2：强制下真实 OR 查询命中两路位图并集。
	seedUsersForSearchIndexTest(t, ts, "green")
	plan := forcedSearchPlan(t, ts, ctx, "Q7Z9", "%Q7Z9%")
	if !strings.Contains(plan, "BitmapOr") ||
		!strings.Contains(plan, "idx_users_nickname_trgm") ||
		!strings.Contains(plan, "idx_users_id_text") {
		t.Fatalf("强制下真实 OR 查询未同时命中两个索引（只建一个索引会在这里红）：\n%s", plan)
	}

	// 判据 3：索引不改变语义 —— 大小写不敏感 + 只命中含词的行（100 行）。
	users, total, err := ts.AdminListUsers(ctx, "q7z9", 50, 0, nil, nil, nil, nil, nil, nil)
	if err != nil {
		t.Fatalf("大小写不敏感搜索 q7z9 失败：%v", err)
	}
	if total != 100 {
		t.Fatalf("搜索 q7z9 应命中 100 行（Q7Z9_%d 系列），实际 total=%d", 100, total)
	}
	for _, u := range users {
		if !strings.Contains(strings.ToLower(u.Nickname), "q7z9") {
			t.Errorf("命中行昵称 %q 不含 q7z9 —— 索引改变了 ILIKE 语义", u.Nickname)
		}
	}

	// 判据 4：id::text 数字分支仍可用（用上面命中行的 id 反查）。
	if len(users) == 0 {
		t.Fatal("搜索 q7z9 返回空列表，无法验证 id 分支")
	}
	idStr := strconv.FormatInt(users[0].ID, 10)
	byID, _, err := ts.AdminListUsers(ctx, idStr, 50, 0, nil, nil, nil, nil, nil, nil)
	if err != nil {
		t.Fatalf("按 id 文本 %s 搜索失败：%v", idStr, err)
	}
	found := false
	for _, u := range byID {
		if u.ID == users[0].ID {
			found = true
		}
	}
	if !found {
		t.Fatalf("按 id 文本 %s 搜索应命中该用户，实际未命中", idStr)
	}
}

// TestAdminUsersSearchIndexes_WithoutIndexesSeqScan 是 RED 对照：
// 删掉两个索引后，强制下同一条查询仍退化 Seq Scan（没有索引可用）。
func TestAdminUsersSearchIndexes_WithoutIndexesSeqScan(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	ts.exec(t, `DROP INDEX IF EXISTS idx_users_nickname_trgm`)
	ts.exec(t, `DROP INDEX IF EXISTS idx_users_id_text`)
	seedUsersForSearchIndexTest(t, ts, "red")
	plan := forcedSearchPlan(t, ts, ctx, "Q7Z9", "%Q7Z9%")
	if !strings.Contains(plan, "Seq Scan") || strings.Contains(plan, "BitmapOr") {
		t.Fatalf("无索引时强制下真实 OR 查询应退化 Seq Scan（说明两个索引都必要）：\n%s", plan)
	}
}
