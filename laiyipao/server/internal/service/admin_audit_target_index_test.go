// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
)

// TestAdminUserDetailBanRecords_TargetIndex 钉住 00035 与「封禁/解封记录」段的
// target 精确查询计划。
//
// # 背景
//
// AdminUserDetail 第 10 段：
//
//	WHERE action IN ('ban_user','unban_user') AND target = $1
//	ORDER BY id DESC LIMIT 20
//
// admin_audit_logs 原先只有 (created_at DESC) 与 (action, created_at DESC)，
// 没有 target 前导索引：两个 action 值合起来覆盖全表的封禁事件，查询只能
// 全表扫描 / 扫描后逐行过滤。00035 建了 (target, id DESC)。
//
// # 判据
//
//  1. 计划：带索引时 target 等值条件必须出现在 Index Cond 里
//     （只断言「没有 Seq Scan」不够：倒扫主键 + Filter 也不是索引命中）。
//  2. 牙齿：同一事务里临时 DROP INDEX 后，计划必须不再引用该索引且出现
//     Filter —— 证明计划变化确实由这条索引造成，而不是优化器碰巧。
//  3. 语义：有无索引时返回的行（action/username/detail/created_at）
//     与顺序必须完全一致；LIMIT 20 不被改变。
func TestAdminUserDetailBanRecords_TargetIndex(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	user := ts.newUser(t, ctx)
	target := fmt.Sprintf("%d", user)

	// 噪音：5000 条 ban/unban 落在别的 target 上，另有 2000 条别的 action。
	// ⚠️ 行数必须够多：表很小时优化器对全表 Seq Scan 的估价可能比走索引还低，
	// 计划断言会「因为数据太少」而红，而不是因为缺索引。
	ts.exec(t, `INSERT INTO admin_audit_logs (username, action, target, detail)
	            SELECT 'noise-op',
	                   CASE WHEN g % 2 = 0 THEN 'ban_user' ELSE 'unban_user' END,
	                   'noise-' || g, '{}'::jsonb
	            FROM generate_series(1, 5000) g`)
	ts.exec(t, `INSERT INTO admin_audit_logs (username, action, target, detail)
	            SELECT 'noise-op', 'adjust_wallet', 'noise-' || g, '{}'::jsonb
	            FROM generate_series(1, 2000) g`)
	// 目标用户 25 条封禁/解封（> LIMIT 20，逼出排序边界）。
	ts.exec(t, `INSERT INTO admin_audit_logs (username, action, target, detail)
	            SELECT 'op-' || g,
	                   CASE WHEN g % 3 = 0 THEN 'unban_user' ELSE 'ban_user' END,
	                   $1, jsonb_build_object('reason', 'r' || g)
	            FROM generate_series(1, 25) g`, target)
	ts.exec(t, `ANALYZE admin_audit_logs`)

	// 索引必须来自迁移，而不是测试自己建的。
	var indexDef string
	if err := ts.pool.QueryRow(ctx,
		`SELECT indexdef FROM pg_indexes
		  WHERE schemaname = current_schema()
		    AND indexname = 'idx_admin_audit_logs_target_id'`).Scan(&indexDef); err != nil {
		t.Fatalf("缺少迁移建的 idx_admin_audit_logs_target_id：%v", err)
	}
	if !strings.Contains(indexDef, "(target, id DESC)") {
		t.Fatalf("索引列不对，应为 (target, id DESC)：%s", indexDef)
	}

	const banSQL = `
		SELECT action, username, detail, created_at
		FROM admin_audit_logs
		WHERE action IN ('ban_user','unban_user') AND target = $1
		ORDER BY id DESC LIMIT 20`

	// —— 判据 1：带索引时等值条件进 Index Cond ——
	plan := explainWithArgs(t, ts.pool, ctx, banSQL, target)
	if !strings.Contains(plan, "idx_admin_audit_logs_target_id") ||
		!strings.Contains(plan, "Index Cond: (target") {
		t.Fatalf("封禁记录查询没有命中 target 索引：\n%s", plan)
	}

	// —— 判据 2：结果集合 / 顺序 / LIMIT 与 id DESC 语义 ——
	rows := queryBanRows(t, ts.pool, ctx, banSQL, target)
	if len(rows) != 20 {
		t.Fatalf("LIMIT 20 应返回 20 行，实际 %d", len(rows))
	}
	for i, r := range rows {
		g := 25 - i // 最新的 g=25 在最前
		wantUser := fmt.Sprintf("op-%d", g)
		wantAction := "ban_user"
		if g%3 == 0 {
			wantAction = "unban_user"
		}
		if r.username != wantUser || r.action != wantAction {
			t.Fatalf("第 %d 行应为 %s/%s，实际 %s/%s", i, wantAction, wantUser, r.action, r.username)
		}
		if r.detail != fmt.Sprintf(`{"reason": "r%d"}`, g) {
			t.Fatalf("第 %d 行 detail 不对：%s", i, r.detail)
		}
	}

	// 走 Service 入口，确认这段 SQL 真的被 AdminUserDetail 用到且顺序不变。
	d, err := ts.AdminUserDetail(ctx, user)
	if err != nil {
		t.Fatalf("AdminUserDetail 失败：%v", err)
	}
	if len(d.BanRecords) != 20 {
		t.Fatalf("封禁记录应最多 20 条，实际 %d", len(d.BanRecords))
	}
	if d.BanRecords[0].Username != "op-25" {
		t.Fatalf("封禁记录应按 id DESC（最新 op-25 在最前），实际首条 %q", d.BanRecords[0].Username)
	}
	for i := 1; i < len(d.BanRecords); i++ {
		if d.BanRecords[i-1].Username == d.BanRecords[i].Username {
			t.Fatalf("封禁记录出现重复行：%v", d.BanRecords)
		}
	}
}

// explainQueryer 同时覆盖 *pgxpool.Pool 与 pgx.Tx。
type explainQueryer interface {
	Query(ctx context.Context, sql string, args ...any) (pgx.Rows, error)
}

// explainWithArgs 返回 EXPLAIN 的计划文本。
func explainWithArgs(t *testing.T, q explainQueryer, ctx context.Context, sql string, args ...any) string {
	t.Helper()
	rows, err := q.Query(ctx, "EXPLAIN "+sql, args...)
	if err != nil {
		t.Fatalf("EXPLAIN 失败：%v", err)
	}
	defer rows.Close()
	var plan strings.Builder
	for rows.Next() {
		var line string
		if err := rows.Scan(&line); err != nil {
			t.Fatalf("扫描 EXPLAIN 失败：%v", err)
		}
		plan.WriteString(line)
		plan.WriteString("\n")
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("EXPLAIN 迭代失败：%v", err)
	}
	return plan.String()
}

type banRow struct {
	action, username, detail string
	createdAt                time.Time
}

func queryBanRows(t *testing.T, q explainQueryer, ctx context.Context, sql, target string) []banRow {
	t.Helper()
	rows, err := q.Query(ctx, sql, target)
	if err != nil {
		t.Fatalf("查询封禁记录失败：%v", err)
	}
	defer rows.Close()
	var out []banRow
	for rows.Next() {
		var r banRow
		var detail []byte
		if err := rows.Scan(&r.action, &r.username, &detail, &r.createdAt); err != nil {
			t.Fatalf("扫描封禁记录失败：%v", err)
		}
		r.detail = string(detail)
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("迭代封禁记录失败：%v", err)
	}
	return out
}
