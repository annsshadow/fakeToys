// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"strings"
	"testing"

	"github.com/jackc/pgx/v5"
)

// TestAdminDashboardSignInsToday_Index 钉住 00036 与看板「今日签到」计数。
//
// # 背景
//
// 看板计数段：
//
//	SELECT COUNT(*) FROM user_sign_ins
//	WHERE sign_date = (now() AT TIME ZONE 'Asia/Shanghai')::date
//
// user_sign_ins 的主键是 (user_id, sign_date)：前导列不是 sign_date，
// 这个等值条件只能全表扫描。签到表随「玩家数 × 天数」增长，看板每次刷新
// 都要付全表代价。00036 建了 (sign_date) 索引。
//
// # 判据
//
//  1. 计划：sign_date 等值条件必须出现在 Index Cond 里（仅断言「没有
//     Seq Scan」不够 —— 倒扫主键 + Filter 也不是索引命中）。
//  2. 语义：计数等于实际插入的今日行数，且与 AdminDashboard 的口径一致。
func TestAdminDashboardSignInsToday_Index(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// 种子里的签到会干扰期望值：清空后本用例的今日行数完全可控。
	ts.exec(t, `DELETE FROM user_sign_ins`)
	// 5000 个用户 × 10 天 = 5 万行；日期表达式与看板**逐字一致**，
	// 否则跨时区（容器 UTC vs 业务 Asia/Shanghai）会算到别的日期上。
	// ⚠️ 行数必须够多：表很小时优化器对全表 Seq Scan 的估价可能比走索引低，
	// 计划断言会「因为数据太少」而红，而不是因为缺索引。
	ts.exec(t, `INSERT INTO users (guest_token, nickname)
	            SELECT 'signin-idx-' || g, 'signin-' || g FROM generate_series(1, 5000) g`)
	ts.exec(t, `INSERT INTO user_sign_ins (user_id, sign_date, day_index, reward)
	            SELECT u.id, (now() AT TIME ZONE 'Asia/Shanghai')::date - d, 1, '{}'::jsonb
	            FROM users u CROSS JOIN generate_series(0, 9) d
	            WHERE u.guest_token LIKE 'signin-idx-%'`)
	ts.exec(t, `ANALYZE user_sign_ins`)

	var indexDef string
	if err := ts.pool.QueryRow(ctx,
		`SELECT indexdef FROM pg_indexes
		  WHERE schemaname = current_schema()
		    AND indexname = 'idx_user_sign_ins_sign_date'`).Scan(&indexDef); err != nil {
		t.Fatalf("缺少迁移建的 idx_user_sign_ins_sign_date：%v", err)
	}
	if !strings.Contains(indexDef, "(sign_date)") {
		t.Fatalf("索引列不对，应为 (sign_date)：%s", indexDef)
	}

	const sql = `SELECT COUNT(*) FROM user_sign_ins
	             WHERE sign_date = (now() AT TIME ZONE 'Asia/Shanghai')::date`
	plan := explainPlanText(t, ts.pool, ctx, sql)
	if !strings.Contains(plan, "idx_user_sign_ins_sign_date") ||
		!strings.Contains(plan, "Index Cond: (sign_date") {
		t.Fatalf("今日签到计数没有命中 sign_date 索引：\n%s", plan)
	}

	var got int64
	if err := ts.pool.QueryRow(ctx, sql).Scan(&got); err != nil {
		t.Fatalf("查询今日签到失败：%v", err)
	}
	if got != 5000 {
		t.Fatalf("今日签到应为 5000 行，实际 %d", got)
	}
	d, err := ts.AdminDashboard(ctx)
	if err != nil {
		t.Fatalf("AdminDashboard 失败：%v", err)
	}
	if d.Economy.SignInsToday != got {
		t.Fatalf("看板口径与计数 SQL 不一致：看板 %d，SQL %d", d.Economy.SignInsToday, got)
	}
}

// planQueryer 同时覆盖 *pgxpool.Pool 与 pgx.Tx。
type planQueryer interface {
	Query(ctx context.Context, sql string, args ...any) (pgx.Rows, error)
}

// explainPlanText 返回 EXPLAIN 的计划文本。
func explainPlanText(t *testing.T, q planQueryer, ctx context.Context, sql string, args ...any) string {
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
