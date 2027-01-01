// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

func TestT4LeaderboardCountsDeltaNullDeletesOnlyZeroBucket(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	// #732: cnt=2 时用户分数变为 NULL，应只减到 1，不能整桶删除。
	_, err := ts.pool.Exec(ctx, `INSERT INTO leaderboard_score_counts(kind, score, shard, cnt)
		VALUES ('__t732__', 10, 0, 2)
		ON CONFLICT (kind, score, shard) DO UPDATE SET cnt = EXCLUDED.cnt`)
	if err != nil {
		t.Fatalf("seed bucket: %v", err)
	}
	_, err = ts.pool.Exec(ctx, `SELECT leaderboard_counts_delta('__t732__', 10, NULL, false, 0)`)
	if err != nil {
		t.Fatalf("delta: %v", err)
	}
	var cnt int64
	err = ts.pool.QueryRow(ctx, `SELECT cnt FROM leaderboard_score_counts WHERE kind='__t732__' AND score=10 AND shard=0`).Scan(&cnt)
	if err != nil {
		t.Fatalf("read bucket: %v", err)
	}
	if cnt != 1 {
		t.Fatalf("cnt=%d want 1 (bucket must remain after 2->1)", cnt)
	}
}

func TestT4MyRankSnapshotTotalAndRankConsistent(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.exec(t, `UPDATE user_progress SET level_exp = 999999 WHERE user_id = $1`, uid)
	got, err := ts.Service.MyRank(ctx, uid, "power")
	if err != nil {
		t.Fatalf("MyRank: %v", err)
	}
	if got.Total <= 0 {
		t.Fatalf("total=%d want >0", got.Total)
	}
	if got.Rank <= 0 || int64(got.Rank) > got.Total {
		t.Fatalf("rank=%d total=%d want 1<=rank<=total", got.Rank, got.Total)
	}
}

func TestT4GameConfigReflectsSkillDocUpdates(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	cfg1 := ts.Service.LoadGameConfig(ctx)
	var id int
	var name string
	if err := ts.pool.QueryRow(ctx, `SELECT id, name FROM skills ORDER BY id LIMIT 1`).Scan(&id, &name); err != nil {
		t.Fatalf("pick skill: %v", err)
	}
	updatedName := name + "_T773"
	if _, err := ts.Service.AdminUpdateSkill(ctx, id, map[string]any{"name": updatedName}); err != nil {
		t.Fatalf("AdminUpdateSkill: %v", err)
	}
	cfg2 := ts.Service.LoadGameConfig(ctx)
	if cfg1.Version == "" || cfg2.Version == "" {
		t.Fatalf("empty config version: v1=%q v2=%q", cfg1.Version, cfg2.Version)
	}
	if cfg1.Version == cfg2.Version {
		t.Fatalf("config version unchanged after skill name update: %s", cfg1.Version)
	}
	found := false
	for _, sk := range cfg2.Skills {
		if sk.ID == id {
			found = true
			if sk.Name != updatedName {
				t.Fatalf("config skill name=%q want %q", sk.Name, updatedName)
			}
		}
	}
	for _, sk := range cfg2.Composite {
		if sk.ID == id {
			found = true
			if sk.Name != updatedName {
				t.Fatalf("config composite skill name=%q want %q", sk.Name, updatedName)
			}
		}
	}
	if !found {
		t.Fatalf("skill %d not found in config", id)
	}
}
