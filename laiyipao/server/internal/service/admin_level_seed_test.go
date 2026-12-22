// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"strconv"
	"strings"
	"testing"
)

// 后台「逐关 override」编辑：seed 是 level_authority 的权威字段之一
// （level_authority.go 的 SELECT 含 seed，玩家侧 seed_str 也读它），
// 但 AdminUpdateLevel 白名单此前没有它，运营只能直接改库。
// 64 位 LCG 值超出 JS 安全整数，所以必须用十进制字符串传输。
func TestAdminUpdateLevelSeedStringAccepted(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	var orig int64
	if err := ts.pool.QueryRow(ctx, `SELECT seed FROM levels WHERE id = 1`).Scan(&orig); err != nil {
		t.Fatalf("读不到关卡种子：%v", err)
	}
	t.Cleanup(func() {
		_, _ = ts.pool.Exec(ctx, `UPDATE levels SET seed = $1 WHERE id = 1`, orig)
	})

	const want int64 = 1234567890123456789 // > 2^53：JS Number 会失精
	row, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"seed": strconv.FormatInt(want, 10)})
	if err != nil {
		t.Fatalf("seed 字符串应被接受：%v", err)
	}
	if row.Seed != strconv.FormatInt(want, 10) {
		t.Errorf("回执 seed 应为 %d，实际 %q", want, row.Seed)
	}
	var got int64
	if err := ts.pool.QueryRow(ctx, `SELECT seed FROM levels WHERE id = 1`).Scan(&got); err != nil || got != want {
		t.Fatalf("库里 seed 应为 %d，实际 %d（err=%v）", want, got, err)
	}
}

func TestAdminUpdateLevelSeedRejectsJSONNumber(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	var before int64
	if err := ts.pool.QueryRow(ctx, `SELECT seed FROM levels WHERE id = 1`).Scan(&before); err != nil {
		t.Fatalf("读不到关卡种子：%v", err)
	}
	// HTTP handler 把 body 解成 map[string]any 时数字就是 float64：
	// 64 位种子在 JS 侧已失精，服务端不能再把它当可信值。
	_, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"seed": float64(42)})
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("JSON number 形式的 seed 应整单拒绝，实际 %v", err)
	}
	if !strings.Contains(err.Error(), "字符串") {
		t.Errorf("错误应说清要用字符串，实际 %v", err)
	}
	var after int64
	_ = ts.pool.QueryRow(ctx, `SELECT seed FROM levels WHERE id = 1`).Scan(&after)
	if after != before {
		t.Errorf("被拒的 patch 不得写库：before=%d after=%d", before, after)
	}
}

func TestAdminUpdateLevelSeedRejectsMalformed(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	for _, bad := range []any{"12x", "", "9223372036854775808", nil, true} {
		if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"seed": bad}); !errors.Is(err, ErrBadInput) {
			t.Errorf("seed=%#v 应 ErrBadInput，实际 %v", bad, err)
		}
	}
}
