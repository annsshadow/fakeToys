// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// 后台审计日志按操作类型/日期筛选的端到端测试（2026-10-31 新一轮第 18 轮）。

import (
	"context"
	"net/url"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"
)

func TestE2EAdminAuditLogsFilter(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)

	_, adminTok := e.newAdmin(t, "audit_f")
	now := time.Now()

	// 三条审计：不同 action / 时间
	if _, err := e.pool.Exec(context.Background(),
		`INSERT INTO admin_audit_logs (admin_id, username, action, target, ip, detail, created_at)
		 VALUES (1, 'admin', 'update_redeem', 'a', '192.0.2.1', '{}'::jsonb, $1),
		        (1, 'ops', 'ban_user', 'b', '192.0.2.2', '{}'::jsonb, $2),
		        (1, 'admin', 'update_redeem', 'c', '192.0.2.3', '{}'::jsonb, $3)`,
		now.Add(-3*time.Hour), now.Add(-2*time.Hour), now.Add(-1*time.Hour)); err != nil {
		t.Fatalf("插入审计日志失败：%v", err)
	}

	// 无筛选 → total=3
	status, body := e.get(t, "/api/v1/admin/audit-logs?limit=100", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("列表应 200，实际 %d %v", status, body)
	}
	totalAll, ok := body["total"].(float64)
	if !ok || totalAll != 3 {
		t.Fatalf("无筛选应 3 条，实际 %v", body["total"])
	}

	// action 筛选 update_redeem → 2 条
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&action=update_redeem", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("action 筛选应 200，实际 %d %v", status, body)
	}
	totalAction, ok := body["total"].(float64)
	if !ok || totalAction != 2 {
		t.Errorf("update_redeem 应 2 条，实际 %v", body["total"])
	}

	// 日期筛选 date_from=-2.5h → 2 条
	from := now.Add(-150 * time.Minute).Format(time.RFC3339)
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&date_from="+url.QueryEscape(from), adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("日期筛选应 200，实际 %d %v", status, body)
	}
	totalDate, ok := body["total"].(float64)
	if !ok || totalDate != 2 {
		t.Errorf("date_from=-2.5h 应 2 条，实际 %v", body["total"])
	}

	// 非法日期 → 400
	status, body = e.get(t, "/api/v1/admin/audit-logs?date_from=not-a-date", adminTok)
	if status != fiber.StatusBadRequest {
		t.Errorf("非法 date_from 应 400，实际 %d %v", status, body)
	}

	// R74：target 对象过滤 —— 「这个对象被动过几次」一次查出。
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&target=a", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("target 筛选应 200，实际 %d %v", status, body)
	}
	if totalTarget, ok := body["total"].(float64); !ok || totalTarget != 1 {
		t.Errorf("target=a 应恰好 1 条，实际 %v", body["total"])
	}
	// 组合：target + action（target=a 的行 action 是 update_redeem）
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&target=a&action=ban_user", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("组合筛选应 200，实际 %d %v", status, body)
	}
	if totalCombo, ok := body["total"].(float64); !ok || totalCombo != 0 {
		t.Errorf("target=a+action=ban_user 应 0 条（对象 a 没有 ban 记录），实际 %v", body["total"])
	}

	// t23：target 改为子串匹配（strpos 字面量，不把 %/_ 当通配符）。
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&target=a", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("target 子串筛选应 200，实际 %d %v", status, body)
	}
	if totalSub, ok := body["total"].(float64); !ok || totalSub != 1 {
		t.Errorf("target=a 应 1 条，实际 %v", body["total"])
	}
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&target=%25", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("target=%% 应 200，实际 %d %v", status, body)
	}
	if totalPct, ok := body["total"].(float64); !ok || totalPct != 0 {
		t.Errorf("target=%% 应按字面量匹配 0 条，实际 %v", body["total"])
	}

	// t23：按管理员用户名过滤（admin_id 之外的常用维度）。
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&username=ops", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("username 筛选应 200，实际 %d %v", status, body)
	}
	if totalUser, ok := body["total"].(float64); !ok || totalUser != 1 {
		t.Errorf("username=ops 应 1 条，实际 %v", body["total"])
	}

	// t27：IP 精确过滤；非法 IP 直接 400（拼错地址不能伪装成「空结果」）。
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&ip=192.0.2.2", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("ip 筛选应 200，实际 %d %v", status, body)
	}
	if totalIP, ok := body["total"].(float64); !ok || totalIP != 1 {
		t.Errorf("ip=192.0.2.2 应 1 条，实际 %v", body["total"])
	}
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&ip=192.0.2.4", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("ip 不命中筛选应 200，实际 %d %v", status, body)
	}
	if totalMiss, ok := body["total"].(float64); !ok || totalMiss != 0 {
		t.Errorf("ip=192.0.2.4 不应命中，实际 %v", body["total"])
	}
	// 半截 IP 不是「合法但空结果」，而是输入错误 → 400。
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&ip=10.1.1.", adminTok)
	if status != fiber.StatusBadRequest {
		t.Errorf("不完整 ip 应 400，实际 %d %v", status, body)
	}
	status, body = e.get(t, "/api/v1/admin/audit-logs?limit=100&ip=not-an-ip", adminTok)
	if status != fiber.StatusBadRequest {
		t.Errorf("非法 ip 应 400，实际 %d %v", status, body)
	}
}
