// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package httpapi

import (
	"encoding/json"
	"testing"

	"github.com/gofiber/fiber/v3"
)

// 留存窗口上限在 HTTP 层的映射：超窗口 / 反转区间必须是 400 bad_input；
// 默认窗口（无 from/to）仍是 200 的 JSON 数组，形状不变。
func TestAdminRetentionWindowGuard(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	_, tok := e.newAdmin(t, "retention-guard")

	cases := []struct{ name, query string }{
		// 367 天（2000-01-01..2001-01-01 含闰年）> MaxRetentionWindowDays(366)。
		{"超窗口", "?from=2000-01-01&to=2001-01-01"},
		// 反转：queryTimeRange 先拒。
		{"反转", "?from=2026-01-02&to=2026-01-01"},
	}
	for _, c := range cases {
		status, body := e.get(t, "/api/v1/admin/retention"+c.query, tok)
		if status != fiber.StatusBadRequest {
			t.Fatalf("%s：应 400，实际 %d %v", c.name, status, body)
		}
		errObj, _ := body["error"].(map[string]any)
		if code, _ := errObj["code"].(string); code != "bad_input" {
			t.Fatalf("%s：错误码应 bad_input，实际 %v", c.name, body)
		}
	}

	status, raw := e.getRaw(t, "/api/v1/admin/retention", tok)
	if status != fiber.StatusOK {
		t.Fatalf("默认窗口应 200，实际 %d %s", status, raw)
	}
	var list []any
	if err := json.Unmarshal(raw, &list); err != nil {
		t.Fatalf("默认窗口响应必须是 JSON 数组（形状不变），实际 %s：%v", raw, err)
	}
}
