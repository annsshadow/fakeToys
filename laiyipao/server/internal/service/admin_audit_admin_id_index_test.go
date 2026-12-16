// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"strings"
	"testing"
)

// TestAdminAuditLogsAdminIDFilter_Index 钉住 00037 与「按管理员筛选审计」。
//
// # 背景
//
// 列表与导出的 where 是 `($2 = 0 OR admin_id = $2)`。admin_id 是外键，
// 却没有任何以它打头的索引；列表每次打开都要算 COUNT(*)，只能全表扫描。
// 旧写法 `COALESCE(admin_id, 0) = $2` 还会把列包在表达式里，即使建了索引也用不上。
//
// # 判据
//
//  1. 索引存在且列为 (admin_id, id DESC)；
//  2. COUNT 的计划命中该索引（Index Cond 里出现 admin_id）；
//  3. 语义不变：adminID > 0 时与旧 COALESCE 谓词行数一致，
//     adminID = 0 时仍是「不过滤」的全量。
func TestAdminAuditLogsAdminIDFilter_Index(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	ts.exec(t, `INSERT INTO admin_users (username, password_hash) VALUES ('idx-test-admin', 'x')
	            ON CONFLICT (username) DO NOTHING`)
	var adminID int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM admin_users WHERE username = 'idx-test-admin'`).Scan(&adminID); err != nil {
		t.Fatalf("读管理员 id 失败：%v", err)
	}

	ts.exec(t, `DELETE FROM admin_audit_logs`)
	// 2 万行：每 10 行有 1 行属于该管理员，其余 admin_id 为 NULL（系统动作）。
	// 行数必须够多，否则优化器对全表扫描的估价可能比走索引低，计划断言会
	// 因为「数据太少」而红，而不是因为缺索引。
	ts.exec(t, `INSERT INTO admin_audit_logs (admin_id, username, action, target, detail, ip, created_at)
		SELECT CASE WHEN g % 10 = 0 THEN $1::bigint END, 'u', 'act', 't' || g,
		       '{}'::jsonb, '', now() - (g || ' seconds')::interval
		FROM generate_series(1, 20000) g`, adminID)
	ts.exec(t, `ANALYZE admin_audit_logs`)

	var indexDef string
	if err := ts.pool.QueryRow(ctx,
		`SELECT indexdef FROM pg_indexes
		  WHERE schemaname = current_schema()
		    AND indexname = 'idx_admin_audit_logs_admin_id_id'`).Scan(&indexDef); err != nil {
		t.Fatalf("缺少迁移建的 idx_admin_audit_logs_admin_id_id：%v", err)
	}
	if !strings.Contains(indexDef, "(admin_id, id DESC)") {
		t.Fatalf("索引列不对，应为 (admin_id, id DESC)：%s", indexDef)
	}

	const countSQL = `SELECT COUNT(*) FROM admin_audit_logs WHERE admin_id = $1`
	plan := explainPlanText(t, ts.pool, ctx, countSQL, adminID)
	if !strings.Contains(plan, "idx_admin_audit_logs_admin_id_id") ||
		!strings.Contains(plan, "Index Cond: (admin_id") {
		t.Fatalf("按管理员计数没有命中 admin_id 索引：\n%s", plan)
	}

	var got int64
	if err := ts.pool.QueryRow(ctx, countSQL, adminID).Scan(&got); err != nil {
		t.Fatalf("计数失败：%v", err)
	}
	if got != 2000 {
		t.Fatalf("该管理员的审计行应为 2000，实际 %d", got)
	}
	// 与旧谓词（COALESCE）等价：$2 > 0 时 NULL 行在两种写法下都被排除。
	var legacy int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM admin_audit_logs WHERE COALESCE(admin_id, 0) = $1`, adminID).Scan(&legacy); err != nil {
		t.Fatalf("旧谓词计数失败：%v", err)
	}
	if legacy != got {
		t.Fatalf("新旧谓词结果不一致：新 %d，旧 %d", got, legacy)
	}

	items, total, err := ts.AdminListAuditLogs(ctx, 100, 0, "", adminID, nil, nil, "", "", "")
	if err != nil {
		t.Fatalf("AdminListAuditLogs 失败：%v", err)
	}
	if total != got {
		t.Fatalf("列表 total = %d，应为 %d", total, got)
	}
	for _, it := range items {
		if it.AdminID == nil || *it.AdminID != adminID {
			t.Fatalf("列表混入了别的管理员或 NULL 行：%+v", it.AdminID)
		}
	}

	// adminID = 0 仍是「不过滤」：NULL 行也要算进来。
	if _, totalAll, err := ts.AdminListAuditLogs(ctx, 100, 0, "", 0, nil, nil, "", "", ""); err != nil {
		t.Fatalf("AdminListAuditLogs（不过滤）失败：%v", err)
	} else if totalAll != 20000 {
		t.Fatalf("不过滤时 total = %d，应为 20000", totalAll)
	}
}
