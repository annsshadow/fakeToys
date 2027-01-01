// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

// #512：服务层 Leaderboard 必须与 MyRank 使用同一套 kind 规范化，
// 未知 kind 归入 power 并复用 power 缓存，不能绕过缓存另查一次库。
func TestT4LeaderboardNormalizesUnknownKind(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	if _, err := ts.Leaderboard(ctx, "power", 5); err != nil {
		t.Fatalf("Leaderboard(power): %v", err)
	}
	before := ts.leaderboardCache["power"].hits.Load()
	if _, err := ts.Leaderboard(ctx, "foo", 5); err != nil {
		t.Fatalf("Leaderboard(foo): %v", err)
	}
	if after := ts.leaderboardCache["power"].hits.Load(); after <= before {
		t.Errorf("未知 kind 应规范化为 power 并命中 power 缓存：hits %d -> %d", before, after)
	}
	mr, err := ts.MyRank(ctx, uid, "foo")
	if err != nil {
		t.Fatalf("MyRank(foo): %v", err)
	}
	if mr.Kind != "power" {
		t.Errorf("MyRank(foo).Kind=%q，期望 power", mr.Kind)
	}
}
