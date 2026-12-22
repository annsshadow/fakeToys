// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"fmt"
	"testing"
)

// TestAdminListLevelsLimitOffsetContract 钉住 t956：
// /admin/levels 与其它后台列表同一分页口径（缺省 50、上限 200），
// offset 不再因为 limit<=0 而被静默忽略。
func TestAdminListLevelsLimitOffsetContract(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// 造出 >200 关：种子约 100 关，再补 id 1001..1250（名称唯一）。
	for i := 0; i < 250; i++ {
		ts.exec(t, `
			INSERT INTO levels (id, chapter, name, seed, base_hp, wave_count, difficulty,
				energy_cost, star_targets, terrain_config)
			VALUES ($1, 99, $2, 0, 100, 1, 1000, 5, '[]'::jsonb, '[]'::jsonb)`,
			1001+i, fmt.Sprintf("审计关卡 %d", 1001+i))
	}
	var total int64
	if err := ts.pool.QueryRow(ctx, `SELECT COUNT(*) FROM levels`).Scan(&total); err != nil {
		t.Fatalf("关卡总数：%v", err)
	}
	if total <= 200 {
		t.Fatalf("夹具应有 >200 关，实际 %d", total)
	}

	// limit=500 → 夹到上限 200（改前无上限，会回全部行）。
	items, gotTotal, err := ts.AdminListLevels(ctx, 0, "", 500, 0)
	if err != nil {
		t.Fatalf("limit=500 读取失败：%v", err)
	}
	if gotTotal != total {
		t.Fatalf("total 应是真实总数 %d，实际 %d", total, gotTotal)
	}
	if len(items) != 200 {
		t.Fatalf("limit=500 应回上限 200 行，实际 %d（改前会回全部 %d 行）", len(items), total)
	}

	// limit=0 / 负数 → 与其它后台端点一致：缺省 50。
	for _, limit := range []int{0, -1} {
		items, _, err = ts.AdminListLevels(ctx, 0, "", limit, 0)
		if err != nil {
			t.Fatalf("limit=%d 读取失败：%v", limit, err)
		}
		if len(items) != 50 {
			t.Fatalf("limit=%d 应走缺省 50 行，实际 %d（改前是不限制）", limit, len(items))
		}
	}

	// offset 始终生效：limit=0 时也要从第 51 行开始（改前 offset 被忽略）。
	page, _, err := ts.AdminListLevels(ctx, 0, "", 200, 0)
	if err != nil {
		t.Fatalf("基准页读取失败：%v", err)
	}
	second, _, err := ts.AdminListLevels(ctx, 0, "", 0, 50)
	if err != nil {
		t.Fatalf("limit=0&offset=50 读取失败：%v", err)
	}
	if len(second) != 50 || len(page) <= 50 || second[0].ID != page[50].ID {
		got := 0
		if len(second) > 0 {
			got = second[0].ID
		}
		t.Fatalf("limit=0 时 offset 应生效（首行应为第 51 行的 id=%d），实际 id=%d、%d 行",
			page[50].ID, got, len(second))
	}
}
