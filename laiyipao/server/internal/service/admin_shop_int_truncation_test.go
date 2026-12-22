// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"strings"
	"testing"
)

// t935：AdminUpdateShopItem 的整数字段同样是 toInt64 的截断语义。
//
// 旧行为：{"limit_per_day":1.9} 落库为 1；{"price":{"coin":1.9}} 落库为 1；
// sort_order 同理。运营看到 200，拿到的却是没输入过的值。
func TestAdminUpdateShopItemRejectsFractionalInts(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	var (
		itemID      int64
		beforeLimit int
		beforeSort  int
	)
	if err := ts.pool.QueryRow(ctx,
		`SELECT id, limit_per_day, sort_order FROM shop_items ORDER BY id LIMIT 1`).
		Scan(&itemID, &beforeLimit, &beforeSort); err != nil {
		t.Fatalf("读商城种子失败：%v", err)
	}

	cases := []struct {
		field string
		patch map[string]any
	}{
		{"limit_per_day", map[string]any{"limit_per_day": 1.9}},
		{"sort_order", map[string]any{"sort_order": 2.5}},
		{"price", map[string]any{"price": map[string]any{"coin": 1.9}}},
		{"payload", map[string]any{"payload": map[string]any{"coin": 1.9}}},
	}
	for _, c := range cases {
		t.Run(c.field, func(t *testing.T) {
			_, err := ts.AdminUpdateShopItem(ctx, itemID, c.patch)
			if !errors.Is(err, ErrBadInput) {
				t.Fatalf("%s 传小数应被拒绝（ErrBadInput），实际：%v", c.field, err)
			}
			if !strings.Contains(err.Error(), c.field) {
				t.Errorf("错误信息应带字段名 %q，实际：%v", c.field, err)
			}
		})
	}

	// 全部被拒后 limit/sort 仍是原值（没有截断落库）。
	var afterLimit, afterSort int
	if err := ts.pool.QueryRow(ctx,
		`SELECT limit_per_day, sort_order FROM shop_items WHERE id = $1`, itemID).
		Scan(&afterLimit, &afterSort); err != nil {
		t.Fatalf("读回商城行失败：%v", err)
	}
	if afterLimit != beforeLimit || afterSort != beforeSort {
		t.Errorf("被拒绝的写入改动了数据：改前 limit=%d sort=%d，改后 limit=%d sort=%d",
			beforeLimit, beforeSort, afterLimit, afterSort)
	}
}

// TestAdminUpdateShopItemInt4Bounds：limit_per_day / sort_order 是 PostgreSQL
// INTEGER，越界必须在校验层 400，而不是让 UPDATE 的编码错误变成 500。
func TestAdminUpdateShopItemInt4Bounds(t *testing.T) {
	const int4Max = 1<<31 - 1
	const int4Min = -(1 << 31)

	ts := openScratchService(t)
	ctx := context.Background()

	var itemID int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM shop_items ORDER BY id LIMIT 1`).Scan(&itemID); err != nil {
		t.Fatalf("读商城种子失败：%v", err)
	}

	// 边界值通过并原样落库（整数值的 float，来自 JSON 解码）。
	if _, err := ts.AdminUpdateShopItem(ctx, itemID,
		map[string]any{"limit_per_day": float64(int4Max), "sort_order": float64(int4Min)}); err != nil {
		t.Fatalf("int4 边界值应通过，实际：%v", err)
	}
	var gotLimit, gotSort int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT limit_per_day, sort_order FROM shop_items WHERE id = $1`, itemID).
		Scan(&gotLimit, &gotSort); err != nil {
		t.Fatalf("读回商城行失败：%v", err)
	}
	if gotLimit != int4Max || gotSort != int4Min {
		t.Errorf("边界值落库为 limit=%d sort=%d，期望 limit=%d sort=%d",
			gotLimit, gotSort, int4Max, int4Min)
	}

	// 越界拒绝。
	for _, c := range []struct {
		field string
		patch map[string]any
	}{
		{"limit_per_day", map[string]any{"limit_per_day": float64(int4Max) + 1}},
		{"sort_order", map[string]any{"sort_order": float64(int4Max) + 1}},
		{"sort_order", map[string]any{"sort_order": float64(int4Min) - 1}},
	} {
		_, err := ts.AdminUpdateShopItem(ctx, itemID, c.patch)
		if !errors.Is(err, ErrBadInput) {
			t.Fatalf("%s=%v 应被拒绝（ErrBadInput），实际：%v", c.field, c.patch[c.field], err)
		}
		if !strings.Contains(err.Error(), c.field) {
			t.Errorf("错误信息应带字段名 %q，实际：%v", c.field, err)
		}
	}
}
