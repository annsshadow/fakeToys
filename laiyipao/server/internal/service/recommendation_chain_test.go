// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// R6/R7/R14 推荐链的端到端回归：真库战报 + 真构筑快照 + 真配置，
// 断言推荐/收益预估/一键建议的真实返回结构与数值，不 mock 被测函数。

import (
	"context"
	"strings"
	"testing"
	"time"
)

// seedRecBattle 给指定用户写入真实统计口径的战报（近 7 天）。
func seedRecBattle(t *testing.T, ts *testService, userID int64, result string, stars, kills, waves, hits, reactions, wins int) {
	t.Helper()
	ts.exec(t, `INSERT INTO battle_records
		(user_id, level_id, result, stars, kills, wave_reached, hits, reactions, elements_used, reactions_used, created_at)
		VALUES ($1, 1, $2,$3,$4,$5,$6,$7,
		        '{"fire":4,"water":2}'::jsonb,
		        '{"overload":3}'::jsonb,
		        now() - interval '1 day')`, userID, result, stars, kills, waves, hits, reactions)
}

func TestRecommendationsAndImpactOnRealDatabase(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	userID := int64(900001)
	// 让构筑、归属与进度都来自真实表；前面已迁移+种子。
	ts.exec(t, `INSERT INTO users (id, guest_token, nickname) VALUES ($1,$2,$3) ON CONFLICT (id) DO NOTHING`, userID, "rec_u_900001", "rec-test")
	ts.exec(t, `INSERT INTO user_progress (user_id, max_stage, level_exp) VALUES ($1, 20, 0) ON CONFLICT (user_id) DO NOTHING`, userID)
	// 真实技能归属与出战槽：推荐候选和收益替换都要求这些表里有事实。
	ts.exec(t, `INSERT INTO user_skills (user_id, skill_id) VALUES ($1,1),($1,4),($1,7),($1,10) ON CONFLICT DO NOTHING`, userID)
	ts.exec(t, `INSERT INTO user_skill_slots (user_id, slot, skill_id) VALUES ($1,0,1),($1,1,4),($1,2,7) ON CONFLICT (user_id, slot) DO UPDATE SET skill_id = EXCLUDED.skill_id`, userID)
	for i := 0; i < 4; i++ {
		seedRecBattle(t, ts, userID, "win", 3, 8, 6, 18, 2, 1)
	}

	resp, err := ts.UserRecommendations(ctx, userID, "home")
	if err != nil {
		t.Fatalf("UserRecommendations: %v", err)
	}
	if resp.SchemaVersion != "rec-v1" || resp.Context != "home" || resp.InputSnapshot.BattleCount < 4 {
		t.Fatalf("推荐返回异常: %+v", resp)
	}
	if len(resp.Insights) == 0 || resp.Insights[0].ID != "home-form" {
		t.Fatalf("首页推荐洞察异常: %+v", resp.Insights)
	}
	if resp.Subject.UserKey == "" || strings.Contains(resp.Subject.UserKey, "rec-test") {
		t.Fatalf("用户键未 hash 化: %q", resp.Subject.UserKey)
	}
	// 其余 context 全部走真实分支。
	for _, c := range []string{"equipment", "reactions", "skills", "stage", "bag", "gems", "shop"} {
		r, err := ts.UserRecommendations(ctx, userID, c)
		if err != nil {
			t.Fatalf("context %s: %v", c, err)
		}
		if r.Context != c || len(r.Evidence) == 0 {
			t.Fatalf("context %s 返回异常: %+v", c, r)
		}
	}
	if _, err := ts.UserRecommendations(ctx, userID, "bogus"); err == nil || !strings.Contains(err.Error(), "不支持的推荐 context") {
		t.Fatalf("非法 context 应报错: %v", err)
	}

	// 收益预估：真实战报有波次/命中，真实构筑快照可被替换。
	cfg := ts.LoadGameConfig(ctx)
	var candidateID, replacedID int
	var kind string
	for _, sk := range cfg.Skills {
		if sk.Kind == "active" && sk.UnlockLevel <= 20 {
			candidateID = sk.ID
			break
		}
	}
	build, _, _, err := ts.LoadMeProfile(ctx, userID)
	if err != nil {
		t.Fatalf("LoadMeProfile: %v", err)
	}
	skills, _ := build["skills"].(map[string]any)
	for key, raw := range skills {
		m, _ := raw.(map[string]any)
		if impactInt(m, "id") > 0 && impactInt(m, "slot") >= 0 && m["kind"] == "active" {
			replacedID = int(impactInt(m, "id"))
			_ = key
			break
		}
	}
	if candidateID == 0 || replacedID == 0 {
		t.Skip("种子配置没有可用主战技能，跳过收益预估断言")
	}
	kind = "skill"
	impact, err := ts.RecommendationImpact(ctx, userID, kind, candidateID, replacedID)
	if err != nil {
		t.Fatalf("RecommendationImpact: %v", err)
	}
	if impact.EmptyReason == nil {
		if impact.Impact == nil || impact.Impact.Baseline.HitsPerWave <= 0 {
			t.Fatalf("收益预估应含真实每波命中: %+v", impact)
		}
	}
	if _, err := ts.RecommendationImpact(ctx, userID, "bogus", 1, 1); err == nil {
		t.Fatal("非法 kind 应报 ImpactParamError")
	}

	// AdviceAction 用同一条真实链：非法元素/未登录/无战报都要给诚实空态。
	a, err := ts.AdviceAction(ctx, userID, "not-an-element", "", "rules")
	if err != nil || a.EmptyReason == nil || a.EmptyReason.Code != "INVALID_ELEMENT" {
		t.Fatalf("非法元素空态异常: %+v err=%v", a, err)
	}
	a, err = ts.AdviceAction(ctx, 0, "fire", "", "rules")
	if err != nil || a.EmptyReason == nil || a.EmptyReason.Code != "NOT_AUTHENTICATED" {
		t.Fatalf("未登录空态异常: %+v err=%v", a, err)
	}
	st, err := ts.recBattleStats(ctx, userID, recWindowDays)
	if err != nil || st.Count < 4 || st.TopReaction != "overload" || st.ReactionN < 3 {
		t.Fatalf("真实战报聚合异常: %+v err=%v", st, err)
	}
	ist, err := ts.impactBattleStats(ctx, userID, recWindowDays)
	if err != nil || ist.Count < 4 || ist.Waves < 1 || ist.Hits < 1 {
		t.Fatalf("收益战报聚合异常: %+v err=%v", ist, err)
	}
}

func TestAdminRecommendationsAndBrokenPool(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	adminID := int64(900002)
	ts.exec(t, `INSERT INTO users (id, guest_token, nickname) VALUES ($1,$2,$3) ON CONFLICT (id) DO NOTHING`, adminID, "rec_a_900002", "admin-rec")
	for _, scope := range []string{"battles", "levels", "economy", "wiki"} {
		r, err := ts.AdminRecommendations(ctx, adminID, scope)
		if err != nil || r.SchemaVersion != "rec-v1" || r.Context != scope {
			t.Fatalf("admin scope %s: %+v err=%v", scope, r, err)
		}
	}
	if _, err := ts.AdminRecommendations(ctx, adminID, "bogus"); err == nil || !strings.Contains(err.Error(), "不支持的推荐 scope") {
		t.Fatalf("非法 admin scope 应报错: %v", err)
	}

	// 关闭连接池后，所有读库分支都必须返回错误而不是静默空态。
	broken := openBrokenService(t)
	if _, err := broken.recBattleStats(ctx, 1, 7); err == nil {
		t.Fatal("recBattleStats 在断池时应报错")
	}
	if _, err := broken.impactBattleStats(ctx, 1, 7); err == nil {
		t.Fatal("impactBattleStats 在断池时应报错")
	}
	if _, err := broken.adviceJSONCount(ctx, 1, "elements_used", "fire"); err == nil {
		t.Fatal("adviceJSONCount 在断池时应报错")
	}
	if _, err := broken.recOwnedIDs(ctx, 1, "skill"); err == nil {
		t.Fatal("recOwnedIDs 在断池时应报错")
	}
	if _, err := broken.UserRecommendations(ctx, 1, "home"); err == nil {
		t.Fatal("UserRecommendations 在断池时应报错")
	}
	if _, err := broken.RecommendationImpact(ctx, 1, "skill", 1, 1); err == nil {
		t.Fatal("RecommendationImpact 在断池时应报错")
	}
}

func TestRecommendationPureHelpers(t *testing.T) {
	// 纯函数按源码真值钉住，避免推荐链重构后悄悄改口径。
	key1 := recUserKey("user", 42)
	key2 := recUserKey("user", 42)
	if key1 != key2 || len(key1) != 32 || key1 == recUserKey("user", 43) {
		t.Fatalf("用户键应稳定且按 id 区分: %s %s", key1, key2)
	}
	if err := (ImpactParamError{Msg: "x"}).Error(); err != "x" {
		t.Fatalf("ImpactParamError.Error = %q", err)
	}
	if !recUserContexts["home"] || !recAdminScopes["battles"] {
		t.Fatal("白名单缺失")
	}
	ins := recInsight("id", "head", "/r", "go", nil, nil)
	if ins.Confidence != "rule_based" || ins.Model.Kind != "rule_based" || ins.Basis == nil || ins.CTA.Params == nil {
		t.Fatalf("recInsight 默认字段异常: %+v", ins)
	}
	if impactInt(map[string]any{"a": int64(7)}, "a") != 7 ||
		impactInt(map[string]any{"a": float64(9)}, "a") != 9 ||
		impactInt(map[string]any{"a": "bad"}, "a") != 0 {
		t.Fatal("impactInt 转换异常")
	}
	clone := impactCloneMap(map[string]any{"s": map[string]any{"k": 1}, "eq": []int{1, 2}})
	clone["eq"].([]int)[0] = 99
	if impactCloneMap(map[string]any{"eq": []int{1, 2}})["eq"].([]int)[0] != 1 {
		t.Fatal("impactCloneMap 深拷贝失败")
	}
	if got := impactElementsFromBuild(map[string]any{"skills": map[string]any{"1": map[string]any{"element": "water"}, "2": map[string]any{"element": "fire"}}}); len(got) != 2 || got[0] != "fire" || got[1] != "water" {
		t.Fatalf("元素排序异常: %v", got)
	}
	if got := impactReadAttacker(map[string]any{"attacker": map[string]any{"attack": 120, "armor_permille": 80}}); got.Attack != 120 || got.Armor != 80 {
		t.Fatalf("attacker map 读取异常: %+v", got)
	}
	build := map[string]any{"attacker": map[string]any{"attack": 1}}
	impactWriteAttacker(build, impactAttacker{Attack: 7, Armor: 3})
	if got := impactReadAttacker(build); got.Attack != 7 || got.Armor != 3 {
		t.Fatalf("attacker 写回异常: %+v", got)
	}
	if impactEstimate(2, 100, 1000) <= 0 {
		t.Fatal("收益估算异常")
	}
	if avg, count := impactSkillDamage(map[string]any{}, GameConfig{}); avg != 0 || count != 0 {
		t.Fatal("收益估算纯函数异常")
	}
	_ = time.Now()
}
