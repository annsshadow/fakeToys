// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

// TestAdminListRecomputesLargeLimitUsesCap 守住台账分页的 limit 语义：
// 请求超过上限时应拿到上限（200），而不是回落到缺省 50。
//
// 改前是 `if f.Limit <= 0 || f.Limit > 200 { f.Limit = 50 }`：
// ?limit=500 只返回 50 行，客户端「要更多」反而得到更少，且不报错。
func TestAdminListRecomputesLargeLimitUsesCap(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	ts.exec(t, `INSERT INTO users (guest_token, nickname, is_guest, status)
		VALUES ('g_rc_cap','rc_cap',TRUE,1)`)
	var uid int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM users WHERE guest_token='g_rc_cap'`).Scan(&uid); err != nil {
		t.Fatalf("回读新用户 id：%v", err)
	}
	for i := 0; i < 60; i++ {
		ts.exec(t, `
			INSERT INTO settle_recomputes
			  (battle_id, user_id, level_id, reported_score, reported_kills,
			   reported_duration_ms, reported_hash, mismatched_fields, mode, rejected, engine_version)
			VALUES ($1,$2,1,100,10,60000,'h',$3,$4,FALSE,'skills-only/v1')`,
			i+1, uid, []string{}, RecomputeShadow)
	}

	items, total, err := ts.AdminListRecomputes(ctx, RecomputeFilter{Limit: 500})
	if err != nil {
		t.Fatalf("limit=500 读取失败：%v", err)
	}
	if total != 60 {
		t.Fatalf("total 应 60，实际 %d", total)
	}
	if len(items) != 60 {
		t.Fatalf("limit=500 应夹到上限 200 并返回全部 60 行，实际 %d 行（改前会回落到缺省 50）", len(items))
	}

	// 缺省 / 非正数仍是缺省 50。
	items, _, err = ts.AdminListRecomputes(ctx, RecomputeFilter{})
	if err != nil {
		t.Fatalf("缺省 limit 读取失败：%v", err)
	}
	if len(items) != 50 {
		t.Fatalf("缺省 limit 应 50 行，实际 %d", len(items))
	}
}
