// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"strings"
	"testing"
)

// t932：AdminUpdateLevel 的整数字段不接受「截断」。
//
// 旧行为：toInt64 对 float64 直接 int64(n)，{"base_hp": 1.9} 会静默变成 1。
// 新行为：带小数部分的浮点整单拒绝，错误信息带字段名（HTTP 层映射 400）。
func TestAdminUpdateLevelRejectsFractionalIntegers(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	before, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("改前 PlayerLevel(1) 失败：%v", err)
	}

	cases := []struct {
		field string
		patch map[string]any
	}{
		{"base_hp", map[string]any{"base_hp": 1.9}},
		{"wave_count", map[string]any{"wave_count": 2.5}},
		{"difficulty", map[string]any{"difficulty": 1.5}},
		{"energy_cost", map[string]any{"energy_cost": 2.5}},
		{"star_targets", map[string]any{"star_targets": []any{float64(1), 1.9}}},
	}
	for _, c := range cases {
		t.Run(c.field, func(t *testing.T) {
			_, err := ts.AdminUpdateLevel(ctx, 1, c.patch)
			if !errors.Is(err, ErrBadInput) {
				t.Fatalf("%s 传小数应被拒绝（ErrBadInput），实际：%v", c.field, err)
			}
			if !strings.Contains(err.Error(), c.field) {
				t.Errorf("错误信息应带字段名 %q，实际：%v", c.field, err)
			}
		})
	}

	// 全部被拒后库里仍是原值：没有发生「截断后落库」。
	after, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("改后 PlayerLevel(1) 失败：%v", err)
	}
	if after.BaseHP != before.BaseHP || after.Difficulty != before.Difficulty ||
		after.EnergyCost != before.EnergyCost {
		t.Errorf("被拒绝的写入改动了数据：改前 hp=%d diff=%d cost=%d，改后 hp=%d diff=%d cost=%d",
			before.BaseHP, before.Difficulty, before.EnergyCost,
			after.BaseHP, after.Difficulty, after.EnergyCost)
	}
}

// TestAdminUpdateLevelDifficultyInt4Bounds：difficulty 列是 PostgreSQL INTEGER，
// 上限必须在校验层拦下（400），而不是让 UPDATE 报 22003 变成 500。
func TestAdminUpdateLevelDifficultyInt4Bounds(t *testing.T) {
	const int4Max = 1<<31 - 1

	ts := openScratchService(t)
	ctx := context.Background()

	// 边界值通过，并沿读路径原样出现。
	row, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"difficulty": float64(int4Max)})
	if err != nil {
		t.Fatalf("difficulty=int4 上限应通过，实际：%v", err)
	}
	if row.Difficulty != int4Max {
		t.Errorf("回执 difficulty=%d，期望 %d", row.Difficulty, int4Max)
	}
	gl, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("PlayerLevel(1) 失败：%v", err)
	}
	if gl.Difficulty != int4Max {
		t.Errorf("玩家侧 difficulty=%d，期望 %d", gl.Difficulty, int4Max)
	}

	// 上限 + 1 在校验层拒绝。
	_, err = ts.AdminUpdateLevel(ctx, 1, map[string]any{"difficulty": float64(int4Max) + 1})
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("difficulty=int4 上限+1 应被拒绝（ErrBadInput），实际：%v", err)
	}
	if !strings.Contains(err.Error(), "difficulty") {
		t.Errorf("错误信息应带字段名 difficulty，实际：%v", err)
	}

	// 拒绝后仍是边界值。
	gl2, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("拒绝后 PlayerLevel(1) 失败：%v", err)
	}
	if gl2.Difficulty != int4Max {
		t.Errorf("被拒绝的写入改动了 difficulty：%d", gl2.Difficulty)
	}
}
