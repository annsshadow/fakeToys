// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 第 12 轮的「两阶段验真统计」当年只改了 AdminListUsers，漏了
// AdminUserDetail：详情页仍对 replay_verifications⋈battle_records 做全表
// GROUP BY，查一个用户却聚合全服。本测试钉住详情页回填的正确性（两次验真：
// 一次匹配、一次不匹配），防止两阶段改造把计数改错。

import (
	"context"
	"testing"
)

func TestAdminUserDetailVerifyStatsFilled(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

	// 验真要求非空哈希（verify.go 新增空值拒绝），这里用真哈希的结算上报。
	in, tp, err := ts.realHashSettle(t, ctx, uid, 1)
	if err != nil {
		t.Fatalf("realHashSettle 失败：%v", err)
	}
	if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, in); err != nil {
		t.Fatalf("结算失败：%v", err)
	}
	var battleID int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM battle_records WHERE user_id = $1 ORDER BY id DESC LIMIT 1`, uid).Scan(&battleID); err != nil {
		t.Fatalf("读战报失败：%v", err)
	}

	// 同一局验真两次：一次匹配、一次不匹配（重验允许，正是「行数放大」的来源）。
	if _, err := ts.VerifyReplay(ctx, uid, battleID, in.ReplayHash); err != nil {
		t.Fatalf("匹配验真失败：%v", err)
	}
	if _, err := ts.VerifyReplay(ctx, uid, battleID, "ffffffffffffffff"); err != nil {
		t.Fatalf("不匹配验真失败：%v", err)
	}

	detail, err := ts.AdminUserDetail(ctx, uid)
	if err != nil {
		t.Fatalf("详情失败：%v", err)
	}
	if detail.User.VerifyChecked != 2 {
		t.Errorf("详情页验真次数应为 2，实际 %d", detail.User.VerifyChecked)
	}
	if detail.User.VerifyMismatched != 1 {
		t.Errorf("详情页不匹配次数应为 1，实际 %d", detail.User.VerifyMismatched)
	}

	// 零验真的用户必须是 0/0（聚合零行不能是 NULL 或别的用户的数）。
	other := ts.newUser(t, ctx)
	empty, err := ts.AdminUserDetail(ctx, other)
	if err != nil {
		t.Fatalf("无验真用户详情失败：%v", err)
	}
	if empty.User.VerifyChecked != 0 || empty.User.VerifyMismatched != 0 {
		t.Errorf("无验真用户应为 0/0，实际 %d/%d",
			empty.User.VerifyChecked, empty.User.VerifyMismatched)
	}
}
