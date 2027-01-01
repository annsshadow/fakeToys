// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/json"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// #561：防线挑战落库时必须把实际窃取到的 loot 写进 defense_challenges.loot。
func TestT4DefenseChallengeRecordsLoot(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	owner := ts.newUser(t, ctx)
	attacker := ts.newUser(t, ctx)
	ts.grant(t, ctx, owner, map[string]int64{"coin": 100000})
	dv, err := ts.SaveDefense(ctx, owner, SaveDefenseInput{Name: "防守"})
	if err != nil {
		t.Fatalf("保存防线: %v", err)
	}
	res, err := ts.ChallengeDefense(ctx, attacker, dv.ID, validChallenge())
	if err != nil {
		t.Fatalf("挑战防线: %v", err)
	}
	if len(res.Stolen) == 0 {
		t.Fatal("测试前置失败：本次挑战未产生窃取，无法验证 loot 落库")
	}
	var lootRaw string
	if err := ts.db.Pool.QueryRow(ctx,
		`SELECT loot::text FROM defense_challenges WHERE defense_id = $1 AND challenger_id = $2 ORDER BY id DESC LIMIT 1`,
		dv.ID, attacker).Scan(&lootRaw); err != nil {
		t.Fatalf("读挑战记录: %v", err)
	}
	var loot map[string]int64
	if err := json.Unmarshal([]byte(lootRaw), &loot); err != nil {
		t.Fatalf("解析 loot: %v", err)
	}
	if len(loot) == 0 || loot["coin"] != res.Stolen["coin"] {
		t.Errorf("落库 loot=%v，期望与响应窃取 %v 一致", loot, res.Stolen)
	}
}

// #599：被偷次数达到每日上限后，挑战者仍算赢，防线 wins 必须照常 +1。
func TestT4DefenseWinsCountAfterStolenCap(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	owner := ts.newUser(t, ctx)
	attacker := ts.newUser(t, ctx)
	dv, err := ts.SaveDefense(ctx, owner, SaveDefenseInput{Name: "战绩防线"})
	if err != nil {
		t.Fatalf("保存防线: %v", err)
	}
	ts.exec(t,
		`INSERT INTO user_daily_challenges (user_id, challenge_date, attempts, stolen_times)`+
			` VALUES ($1, $3, 0, $2) ON CONFLICT (user_id, challenge_date) DO UPDATE SET stolen_times = $2`,
		owner, DefenseStolenLimit, periodStart(nowFunc(), "daily"))
	res, err := ts.ChallengeDefense(ctx, attacker, dv.ID, validChallenge())
	if err != nil {
		t.Fatalf("挑战防线: %v", err)
	}
	if !res.Won {
		t.Fatal("测试前置失败：挑战应判胜")
	}
	var wins int
	if err := ts.db.Pool.QueryRow(ctx, `SELECT wins FROM defenses WHERE id = $1`, dv.ID).Scan(&wins); err != nil {
		t.Fatalf("读 wins: %v", err)
	}
	if wins != 1 {
		t.Errorf("偷满上限后胜利防线 wins=%d，期望 1", wins)
	}
}

// #722：ResetMastery 清空 extra_slot 节点后，必须裁掉超预算的 user_skill_slots。
func TestT4ResetMasteryTrimsOverBudgetSlots(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"mastery_reset": 1})
	ts.exec(t, `UPDATE user_progress SET mastery_points = 30 WHERE user_id = $1`, uid)
	type chain struct {
		family string
		slot   int
	}
	var chains []chain
	rows, err := ts.db.Pool.Query(ctx, `SELECT family, slot FROM mastery_nodes WHERE kind = $1 AND layer = 3 ORDER BY family LIMIT 2`, "extra_slot")
	if err != nil {
		t.Fatalf("查系: %v", err)
	}
	for rows.Next() {
		var c chain
		if err := rows.Scan(&c.family, &c.slot); err != nil {
			t.Fatal(err)
		}
		chains = append(chains, c)
	}
	rows.Close()
	if len(chains) < 2 {
		t.Fatal("测试前置失败：不足 2 个 extra_slot 系")
	}
	for _, c := range chains {
		ts.exec(t,
			`INSERT INTO user_mastery_nodes (user_id, node_id)`+
				` SELECT $1, id FROM mastery_nodes WHERE family = $2 AND slot = $3 AND layer <= 3 ON CONFLICT DO NOTHING`,
			uid, c.family, c.slot)
	}
	extra, err := ts.ExtraSlots(ctx, uid)
	if err != nil {
		t.Fatalf("ExtraSlots: %v", err)
	}
	if extra < 2 {
		t.Fatalf("测试前置失败：额外槽位 %d < 2", extra)
	}
	ts.exec(t,
		`INSERT INTO user_skill_slots (user_id, slot, skill_id)`+
			` SELECT $1, s.slot, k.id FROM generate_series(0, 5) s(slot)`+
			` JOIN (SELECT id FROM skills ORDER BY id LIMIT 1) k ON true ON CONFLICT DO NOTHING`, uid)
	if _, err := ts.ResetMastery(ctx, uid); err != nil {
		t.Fatalf("ResetMastery: %v", err)
	}
	var slots []int
	rows2, err := ts.db.Pool.Query(ctx, `SELECT slot FROM user_skill_slots WHERE user_id = $1 ORDER BY slot`, uid)
	if err != nil {
		t.Fatal(err)
	}
	for rows2.Next() {
		var slot int
		if err := rows2.Scan(&slot); err != nil {
			t.Fatal(err)
		}
		slots = append(slots, slot)
	}
	rows2.Close()
	if len(slots) > int(domain.BaseSkillSlots) {
		t.Errorf("重铸后仍占 %d 个槽位 %v，超出基础预算 %d", len(slots), slots, domain.BaseSkillSlots)
	}
}

// #480：enemy_id 强转 int32 会把 2^32+1 折成 1，误放行不存在的敌人。
func TestT4AdminUpdateLevelWavesRejectsInt32Wrap(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	waves := []AdminLevelWaveView{{WaveIndex: 0, Spawns: []domain.Spawn{{EnemyID: 1<<32 + 1, Count: 1}}}}
	if _, err := ts.AdminUpdateLevelWaves(ctx, 1, waves); err == nil {
		t.Error("enemy_id=2^32+1 被静默折成 1 并放行，期望 ErrBadInput")
	}
	uid := ts.newUser(t, ctx)
	if err := ts.requireAllOwned(ctx, uid, "user_skills", "skill_id", []int{1<<32 + 1}, "未拥有技能 %d"); err == nil {
		t.Error("requireAllOwned 将 2^32+1 折成 1 并放行，期望 ErrBadInput")
	}
}

// #559：user_daily_state 写入后从不读取、也不在 prune 覆盖，不应再产生新行。
func TestT4NoUnreadDailyStateRows(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	if _, err := ts.ListMails(ctx, uid, 50); err != nil {
		t.Fatalf("ListMails: %v", err)
	}
	var states int
	if err := ts.db.Pool.QueryRow(ctx, `SELECT COUNT(*) FROM user_daily_state WHERE user_id = $1`, uid).Scan(&states); err != nil {
		t.Fatal(err)
	}
	if states != 0 {
		t.Errorf("user_daily_state 新增了 %d 行无人读取且未 prune 的垃圾数据", states)
	}
}
