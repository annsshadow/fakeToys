// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

// #594：开关护盾/重新保存防线时，响应必须回读既有 wins/losses，不能零值覆盖。
func TestT4SaveDefensePreservesWinsLosses(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	if _, err := ts.SaveDefense(ctx, uid, SaveDefenseInput{Name: "战绩防线"}); err != nil {
		t.Fatalf("首次保存防线: %v", err)
	}
	if _, err := ts.db.Pool.Exec(ctx, `UPDATE defenses SET wins = 4, losses = 3 WHERE owner_id = $1`, uid); err != nil {
		t.Fatalf("设置战绩: %v", err)
	}
	for _, hours := range []int{24, 0} {
		view, err := ts.SaveDefense(ctx, uid, SaveDefenseInput{Name: "战绩防线", ShieldHours: hours})
		if err != nil {
			t.Fatalf("shield_hours=%d 保存失败: %v", hours, err)
		}
		if view.Wins != 4 || view.Losses != 3 {
			t.Errorf("shield_hours=%d 响应战绩=%d胜%d负，期望 4胜3负", hours, view.Wins, view.Losses)
		}
		mine, _, err := ts.ListDefenses(ctx, uid)
		if err != nil {
			t.Fatalf("ListDefenses: %v", err)
		}
		if mine == nil || mine.Wins != 4 || mine.Losses != 3 {
			t.Errorf("列表战绩与保存响应不一致：%+v", mine)
		}
	}
}
