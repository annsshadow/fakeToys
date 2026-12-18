// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// 赛季后台端点（t369）：GET /admin/seasons 只读可访问，PUT /admin/seasons/:id
// 需要 admin 且写权限，round-trip 覆盖启停/非法日期/不存在。

import "testing"

func TestAdminSeasonsRoundTrip(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	_, tok := e.newAdmin(t, "seasons")
	_, roTok := e.newAdminRole(t, "seasonsro", "readonly")

	// 先停用全部赛季并造一个未启用行（多个测试共享库时避免唯一索引冲突）。
	e.exec(t, `UPDATE seasons SET enabled = false`)
	e.exec(t, `INSERT INTO seasons (id, code, name, starts_on, ends_on, enabled)
		VALUES (9301, 'api-se', 'API 赛季', CURRENT_DATE, CURRENT_DATE + 3, false)`)

	// GET：readonly 也能读。
	status, body := e.get(t, "/api/v1/admin/seasons", roTok)
	if status != 200 {
		t.Fatalf("GET /admin/seasons（readonly）= %d，期望 200", status)
	}
	items, _ := body["items"].([]any)
	if len(items) == 0 {
		t.Fatalf("GET /admin/seasons 应至少返回 1 条，实得 %v", body)
	}

	// PUT：readonly 是写操作 → 403。
	status, _ = e.put(t, "/api/v1/admin/seasons/9301", roTok, map[string]any{"enabled": true})
	if status != 403 {
		t.Fatalf("readonly PUT = %d，期望 403", status)
	}

	// PUT：admin 启用成功。
	status, body = e.put(t, "/api/v1/admin/seasons/9301", tok, map[string]any{"enabled": true})
	if status != 200 {
		t.Fatalf("admin PUT = %d，期望 200（%v）", status, body)
	}
	item, _ := body["item"].(map[string]any)
	if item["enabled"] != true {
		t.Fatalf("PUT 回执 enabled = %v，期望 true", item["enabled"])
	}

	// 非法日期 → 400。
	status, _ = e.put(t, "/api/v1/admin/seasons/9301", tok, map[string]any{"starts_on": "not-a-date"})
	if status != 400 {
		t.Fatalf("非法日期 PUT = %d，期望 400", status)
	}

	// 不存在 → 404。
	status, _ = e.put(t, "/api/v1/admin/seasons/999999", tok, map[string]any{"enabled": true})
	if status != 404 {
		t.Fatalf("不存在的赛季 PUT = %d，期望 404", status)
	}
}
