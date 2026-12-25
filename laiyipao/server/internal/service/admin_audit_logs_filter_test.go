// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 后台审计日志按操作/管理员/日期范围过滤的测试（2026-10-31 新一轮第 18 轮）。
//
// 审计日志持续增长（每次后台操作都记），运营查「谁在什么时候改了
// 兑换码」此前只能翻页。新增可选 action / admin_id / date_from / date_to。

import (
	"context"
	"testing"
	"time"
)

func TestAdminListAuditLogsFilter(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// 三个管理员 + 三条不同 action 的审计
	adminA := newAdminUser(t, ts)
	adminB := newAdminUser(t, ts)
	now := time.Now()
	seedAuditLog(t, ts, adminA, "alice", "update_redeem", "code#7", "192.0.2.1", now.Add(-3*time.Hour))
	seedAuditLog(t, ts, adminA, "alice", "ban_user", "user#12", "192.0.2.2", now.Add(-2*time.Hour))
	seedAuditLog(t, ts, adminB, "bob", "update_redeem", "code#70", "192.0.2.3", now.Add(-1*time.Hour))

	// 按 action 过滤
	items, total, err := ts.AdminListAuditLogs(ctx, 50, 0, "update_redeem", 0, nil, nil, "", "", "")
	if err != nil {
		t.Fatalf("action 过滤失败：%v", err)
	}
	if total != 2 || len(items) != 2 {
		t.Errorf("update_redeem 应 2 条，实际 total=%d len=%d", total, len(items))
	}
	for _, it := range items {
		if it.Action != "update_redeem" {
			t.Errorf("返回了非 update_redeem 日志：%+v", it)
		}
	}

	// 按管理员过滤
	items, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", adminB, nil, nil, "", "", "")
	if err != nil {
		t.Fatalf("管理员过滤失败：%v", err)
	}
	if total != 1 || len(items) != 1 {
		t.Errorf("adminB 应 1 条，实际 total=%d", total)
	}

	// 按日期范围 [now-2.5h, now-1.5h) → 只含 ban_user（-2h）
	from := now.Add(-150 * time.Minute)
	to := now.Add(-90 * time.Minute)
	items, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", 0, &from, &to, "", "", "")
	if err != nil {
		t.Fatalf("日期过滤失败：%v", err)
	}
	if total != 1 || len(items) != 1 || items[0].Action != "ban_user" {
		t.Errorf("双端日期应只含 ban_user，实际 total=%d", total)
	}

	// 组合：action + 管理员
	items, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "update_redeem", adminA, nil, nil, "", "", "")
	if err != nil {
		t.Fatalf("组合过滤失败：%v", err)
	}
	if total != 1 || len(items) != 1 || items[0].Action != "update_redeem" {
		t.Errorf("update_redeem+adminA 应 1 条，实际 total=%d", total)
	}

	// 按用户名过滤（t23）：admin_id 之外，运营更常知道的是用户名。
	items, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", 0, nil, nil, "", "bob", "")
	if err != nil {
		t.Fatalf("用户名过滤失败：%v", err)
	}
	if total != 1 || len(items) != 1 || items[0].Username != "bob" {
		t.Errorf("bob 应 1 条，实际 total=%d", total)
	}

	// target 是**子串**匹配（t23）：code#7 同时命中 code#7 与 code#70，
	// 且用户输入的 % / _ 不当通配符（strpos 语义）。
	items, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", 0, nil, nil, "code#7", "", "")
	if err != nil {
		t.Fatalf("target 子串过滤失败：%v", err)
	}
	if total != 2 || len(items) != 2 {
		t.Errorf("target=code#7 子串应 2 条，实际 total=%d", total)
	}
	_, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", 0, nil, nil, "%", "", "")
	if err != nil {
		t.Fatalf("target 通配符字面量过滤失败：%v", err)
	}
	if total != 0 {
		t.Errorf("target=%% 应按字面量匹配（0 条），实际 %d", total)
	}

	// IP 随列表返回（t23）：审计取证需要来源地址。
	items, _, err = ts.AdminListAuditLogs(ctx, 50, 0, "", adminB, nil, nil, "", "", "")
	if err != nil {
		t.Fatalf("按管理员取 IP 失败：%v", err)
	}
	if len(items) != 1 || items[0].IP != "192.0.2.3" {
		t.Errorf("adminB 的审计 IP 应为 192.0.2.3，实际 %+v", items)
	}

	// IP 过滤（t27）：精确匹配；前缀不命中（避免 192.0.2.1 误伤 192.0.2.4）。
	items, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", 0, nil, nil, "", "", "192.0.2.2")
	if err != nil {
		t.Fatalf("IP 过滤失败：%v", err)
	}
	if total != 1 || len(items) != 1 || items[0].IP != "192.0.2.2" {
		t.Errorf("ip=192.0.2.2 应 1 条，实际 total=%d len=%d", total, len(items))
	}
	_, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", 0, nil, nil, "", "", "192.0.2.")
	if err != nil {
		t.Fatalf("IP 前缀过滤失败：%v", err)
	}
	if total != 0 {
		t.Errorf("ip 为精确匹配，前缀 192.0.2. 应 0 条，实际 %d", total)
	}
	_, total, err = ts.AdminListAuditLogs(ctx, 50, 0, "", 0, nil, nil, "", "", "192.0.2.5")
	if err != nil {
		t.Fatalf("IP 不命中过滤失败：%v", err)
	}
	if total != 0 {
		t.Errorf("ip=192.0.2.5 不应命中，实际 %d", total)
	}
}

func seedAuditLog(t *testing.T, ts *testService, adminID int64, username, action, target, ip string, at time.Time) {
	t.Helper()
	ctx := context.Background()
	if _, err := ts.db.Pool.Exec(ctx,
		`INSERT INTO admin_audit_logs (admin_id, username, action, target, ip, detail, created_at)
		 VALUES ($1, $2, $3, $4, $5, '{}'::jsonb, $6)`, adminID, username, action, target, ip, at); err != nil {
		t.Fatalf("插入审计日志失败：%v", err)
	}
}
