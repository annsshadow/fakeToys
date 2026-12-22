// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"testing"

	"github.com/laiyipao/server/internal/service"
)

// TestNextBattlesCursorUsesEffectiveLimit 守住 /admin/battles 的下一页游标。
//
// 服务层会把 limit 夹到 [1,200]（service.AdminKeysetLimit）；若此处用原始
// 请求值比较，limit=0/-1/201/500 时 `len(items) == limit` 永远为假，
// next_cursor 恒空，尾部战报整页丢失（R131 G1 在 /admin/users 上修过的同一课）。
func TestNextBattlesCursorUsesEffectiveLimit(t *testing.T) {
	rows := func(n int) []service.AdminBattleView {
		out := make([]service.AdminBattleView, n)
		for i := range out {
			out[i].ID = int64(i + 1)
		}
		return out
	}
	cases := []struct {
		name  string
		items []service.AdminBattleView
		limit int
		want  int64
	}{
		{"缺省 50 满页", rows(50), 50, 50},
		{"limit=0 夹到 50 满页", rows(50), 0, 50},
		{"负 limit 夹到 50 满页", rows(50), -1, 50},
		{"limit=500 夹到 200 满页", rows(200), 500, 200},
		{"limit=201 夹到 200 满页", rows(200), 201, 200},
		{"不满页不给游标", rows(49), 50, 0},
		{"limit=500 但只有 199 行", rows(199), 500, 0},
		{"空页不给游标", nil, 50, 0},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			if got := nextBattlesCursor(c.items, c.limit); got != c.want {
				t.Errorf("nextBattlesCursor(len=%d, limit=%d) = %d，期望 %d",
					len(c.items), c.limit, got, c.want)
			}
		})
	}
}
