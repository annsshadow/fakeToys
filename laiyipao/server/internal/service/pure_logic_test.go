// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"encoding/json"
	"reflect"
	"strings"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

func TestImpactCloneMap(t *testing.T) {
	in := map[string]any{
		"nested": map[string]any{"k": 1},
		"ints":   []int{1, 2},
		"strs":   []string{"a", "b"},
		"anys":   []any{1, "x"},
		"plain":  7,
	}
	out := impactCloneMap(in)
	if !reflect.DeepEqual(out, in) {
		t.Fatalf("clone mismatch: got %v want %v", out, in)
	}
	out["nested"].(map[string]any)["k"] = 2
	out["ints"].([]int)[0] = 9
	out["strs"].([]string)[0] = "z"
	out["anys"].([]any)[0] = 8
	if in["nested"].(map[string]any)["k"] != 1 || in["ints"].([]int)[0] != 1 || in["strs"].([]string)[0] != "a" || in["anys"].([]any)[0] != 1 {
		t.Fatalf("clone is not deep: original = %v", in)
	}
	if got := impactCloneMap(nil); len(got) != 0 {
		t.Fatalf("nil clone = %v", got)
	}
}

func TestImpactInt(t *testing.T) {
	m := map[string]any{"i": 3, "l": int64(5), "f": 7.9, "s": "x"}
	if impactInt(m, "i") != 3 || impactInt(m, "l") != 5 || impactInt(m, "f") != 7 || impactInt(m, "s") != 0 || impactInt(m, "missing") != 0 {
		t.Fatalf("impactInt mismatch: %v", m)
	}
}

func TestImpactSkillDamageAndEstimate(t *testing.T) {
	cfg := GameConfig{
		SkillRules: domain.DefaultSkillRules(),
		Skills: []domain.SeedSkill{
			{ID: 1, Kind: "active", BaseDamage: 100},
			{ID: 2, Kind: "passive", BaseDamage: 1000},
		},
		Composite: []domain.SeedSkill{{ID: 3, Kind: "active", BaseDamage: 200}},
	}
	build := map[string]any{"skills": map[string]any{
		"1":   map[string]any{"id": 1, "level": 5},
		"2":   map[string]any{"id": 2, "level": 5},
		"3":   map[string]any{"id": 3, "level": 1, "element": "fire"},
		"bad": "not a map",
	}}
	avg, count := impactSkillDamage(build, cfg)
	if count != 2 || avg < 140 || avg > 160 {
		t.Fatalf("avg=%v count=%d, want ~150 from two active skills only", avg, count)
	}
	if a, c := impactSkillDamage(map[string]any{}, cfg); a != 0 || c != 0 {
		t.Fatalf("empty build: avg=%v count=%d", a, c)
	}
	if a, c := impactSkillDamage(map[string]any{"skills": map[string]any{"9": map[string]any{"id": 9, "level": 1}}}, cfg); a != 0 || c != 0 {
		t.Fatalf("unknown skill: avg=%v count=%d", a, c)
	}
	// 100 average damage, 100 attack, 2 hits/wave, direct weight 0.4 => 88.
	if got := impactEstimate(2, 100, 100); got != 88 {
		t.Fatalf("impactEstimate = %v, want 88", got)
	}
}

func TestRatingAndImpactUseOnlyDeployedElements(t *testing.T) {
	build := map[string]any{
		"elements": []string{"fire", "ice", "kinetic"},
		"skills": map[string]any{
			"1": map[string]any{"id": 1, "element": "fire", "kind": "active", "slot": 0, "level": 1},
			"2": map[string]any{"id": 2, "element": "kinetic", "kind": "active", "slot": -1, "level": 5},
			"3": map[string]any{"id": 3, "element": "ice", "kind": "passive", "slot": -1},
		},
		"equipment": []int{1, 4, 99999},
	}
	before := computeRating(build, 0)
	if before.ElementCoverage != 1 || before.EquipmentSynergy != 0 || before.MechanicDepth != 1 {
		t.Fatalf("库存技能不能提供出战契合，已解锁被动应计入机制深度：%+v", before)
	}
	cfg := GameConfig{SkillRules: domain.DefaultSkillRules(), Skills: []domain.SeedSkill{
		{ID: 1, Kind: "active", BaseDamage: 100}, {ID: 2, Kind: "active", BaseDamage: 900},
	}}
	if avg, count := impactSkillDamage(build, cfg); count != 1 || avg != 100 {
		t.Fatalf("未上阵技能不应抬高每波预估：%v / %d", avg, count)
	}
	build["skills"].(map[string]any)["2"].(map[string]any)["slot"] = 1
	if after := computeRating(build, 0); after.EquipmentSynergy != 2 || after.Total <= before.Total {
		t.Fatalf("换上同系技能应按已穿戴部件计分：%+v", after)
	}
}

func TestImpactElementsAndSynergy(t *testing.T) {
	cfg := GameConfig{Equipment: []domain.SeedEquipment{
		{ID: 1, Element: domain.ElementFire},
		{ID: 2, Element: domain.ElementIce},
	}}
	build := map[string]any{
		"skills": map[string]any{
			"a": map[string]any{"element": "fire"},
			"b": map[string]any{"element": "ice"},
			"c": map[string]any{"element": "fire"},
			"d": map[string]any{"element": ""},
			"e": "bad",
		},
		"equipment": []int{1, 2, 3},
	}
	els := impactElementsFromBuild(build)
	if !reflect.DeepEqual(els, []string{"fire", "ice"}) {
		t.Fatalf("elements = %v, want [fire ice]", els)
	}
	if got := impactSynergy(build, cfg); got != 2 {
		t.Fatalf("synergy = %d, want 2", got)
	}
}

func TestImpactAttackerRoundTrip(t *testing.T) {
	build := map[string]any{"attacker": AttackerView{Attack: 100, ArmorPermille: 80}}
	got := impactReadAttacker(build)
	if got.Attack != 100 || got.Armor != 80 {
		t.Fatalf("read struct = %+v", got)
	}
	impactWriteAttacker(build, impactAttacker{Attack: 150, Armor: 90})
	view, ok := build["attacker"].(AttackerView)
	if !ok || view.Attack != 150 || view.ArmorPermille != 90 {
		t.Fatalf("write struct = %+v", build["attacker"])
	}
	build = map[string]any{"attacker": map[string]any{"attack": 30, "armor_permille": 40}}
	got = impactReadAttacker(build)
	if got.Attack != 30 || got.Armor != 40 {
		t.Fatalf("read map = %+v", got)
	}
	impactWriteAttacker(build, impactAttacker{Attack: 50, Armor: 60})
	m := build["attacker"].(map[string]any)
	if impactInt(m, "attack") != 50 || impactInt(m, "armor_permille") != 60 {
		t.Fatalf("write map = %v", m)
	}
	if a := impactReadAttacker(map[string]any{}); a != (impactAttacker{}) {
		t.Fatalf("empty attacker = %+v", a)
	}
}

func TestImpactSideUsesRealInputs(t *testing.T) {
	cfg := GameConfig{SkillRules: domain.DefaultSkillRules()}
	build := map[string]any{
		"skills":   map[string]any{"1": map[string]any{"id": 1, "level": 1}},
		"attacker": AttackerView{Attack: 100, ArmorPermille: 200},
	}
	cfg.Skills = []domain.SeedSkill{{ID: 1, Kind: "active", BaseDamage: 100}}
	rating := domain.BuildRating{Total: 42, ElementCoverage: 3, ReactionCoverage: 4}
	side := impactSide(build, cfg, rating, 2, 1)
	if side.RatingTotal != 42 || side.ElementCoverage != 3 || side.ReactionCoverage != 4 {
		t.Fatalf("rating fields = %+v", side)
	}
	if side.AttackPermille != 100 || side.ArmorPermille != 200 || side.HitsPerWave != 2 || side.ReactionsPerWave != 1 {
		t.Fatalf("input fields = %+v", side)
	}
	if side.AvgSkillDamage != 100 || side.EstimatedDamagePerWave != 88 {
		t.Fatalf("derived fields = %+v", side)
	}
}

func TestLevelCoachPureHelpers(t *testing.T) {
	if levelCoachAverage(7, 0) != 0 || levelCoachAverage(7, 2) != 3.5 || levelCoachAverage(10, 3) != 3.3 {
		t.Fatalf("levelCoachAverage mismatch")
	}
	if !levelCoachStuck([]string{"lose", "lose"}) || levelCoachStuck([]string{"lose", "win"}) || levelCoachStuck([]string{"win", "lose", "lose"}) || levelCoachStuck(nil) {
		t.Fatalf("levelCoachStuck mismatch")
	}
	if got := deriveLevelCoachAdvice(LevelCoachItem{}); got.Title != "" || len(got.Suggestions) != 0 {
		t.Fatalf("empty advice = %+v", got)
	}
	cases := []struct {
		it   LevelCoachItem
		want string
	}{
		{LevelCoachItem{Attempts: 1, Stuck: true}, "调整构筑"},
		{LevelCoachItem{Attempts: 2, Wins: 0}, "提升输出"},
		{LevelCoachItem{Attempts: 5, Wins: 2}, "复盘失败波次"},
		{LevelCoachItem{Attempts: 20, Wins: 10}, "保持当前构筑"},
	}
	for _, tc := range cases {
		adv := deriveLevelCoachAdvice(tc.it)
		if adv.Title != "AI · 卡点教练" || len(adv.Suggestions) != 1 || !strings.Contains(adv.Suggestions[0], tc.want) {
			t.Fatalf("advice for %+v = %+v", tc.it, adv)
		}
	}
	if deriveLevelCoachAdvice(LevelCoachItem{Attempts: 20}).Confidence != 100 {
		t.Fatalf("confidence should cap at 100")
	}
	now := time.Date(2026, 11, 30, 15, 4, 5, 0, time.FixedZone("CST", 8*3600))
	from, to := levelCoachWindow(now)
	if from.Format("2006-01-02") != "2026-10-31" || to.Format("2006-01-02") != "2026-12-01" {
		t.Fatalf("window = %s..%s", from, to)
	}
}

func TestAggregateLevelCoach(t *testing.T) {
	now := time.Date(2026, 11, 30, 12, 0, 0, 0, time.UTC)
	resp := AggregateLevelCoach([]levelCoachRow{
		{LevelID: 2, Attempts: 5, Wins: 1, BestWave: 9, WaveSum: 18, LastResult: "lose", RecentResults: []string{"lose", "lose"}},
		{LevelID: 3, Attempts: 5, Wins: 5, BestWave: 10, WaveSum: 50, LastResult: "win", RecentResults: []string{"win"}},
		{LevelID: 1, Attempts: 4, Wins: 0, BestWave: 3, WaveSum: 7, LastResult: "lose"},
	}, now)
	if resp.WindowDays != 30 || resp.WindowFrom != "2026-10-31" || resp.WindowTo != "2026-11-30" {
		t.Fatalf("window = %+v", resp)
	}
	ids := []int{resp.Items[0].LevelID, resp.Items[1].LevelID, resp.Items[2].LevelID}
	if !reflect.DeepEqual(ids, []int{2, 3, 1}) {
		t.Fatalf("sort order = %v", ids)
	}
	if resp.Items[0].AvgWave != 3.6 || !resp.Items[0].Stuck || resp.Items[0].Coach.Confidence != 50 {
		t.Fatalf("item 0 = %+v", resp.Items[0])
	}
	if resp.Items[1].Stuck || resp.Items[1].Coach.Suggestions[0] != "保持当前构筑，继续挑战更高波次" {
		t.Fatalf("item 1 = %+v", resp.Items[1])
	}
	if !reflect.DeepEqual(AggregateLevelCoach(nil, now).Items, []LevelCoachItem{}) {
		t.Fatalf("nil rows should yield empty items")
	}
}

func TestAggregateReactionDamageImpact(t *testing.T) {
	valid := validReactionKeys()
	first := string(domain.ReactionSteamBurst)
	second := string(domain.ReactionOverheat)
	if !valid[first] || !valid[second] || valid["not_a_reaction"] {
		t.Fatalf("valid keys = %v", valid)
	}
	now := time.Date(2026, 11, 30, 12, 0, 0, 0, time.UTC)
	events := []domain.ReactionTimelineEvent{
		{Reaction: first, Damage: 30}, {Reaction: first, Damage: 70},
		{Reaction: second, Damage: 100}, {Reaction: "not_a_reaction", Damage: 999},
	}
	resp := AggregateReactionDamageImpact(events, map[string]int64{first: 7, second: 3}, 4, now)
	if resp.WindowDays != 30 || resp.WindowFrom != "2026-10-31" || resp.WindowTo != "2026-11-30" || resp.ExcludedOldBattles != 4 {
		t.Fatalf("meta = %+v", resp)
	}
	// 同等占比按 reaction 字典序排列：overheat 在 steam_burst 之前。
	if len(resp.Items) != 2 || resp.Items[1].Reaction != first || resp.Items[1].TotalDamage != 100 || resp.Items[1].Events != 2 || resp.Items[1].Count != 7 || resp.Items[1].DamageSharePct != 50 {
		t.Fatalf("items = %+v", resp.Items)
	}
	if resp.Items[0].DamageSharePct != 50 || resp.Items[0].Reaction != second {
		t.Fatalf("first item = %+v", resp.Items[0])
	}
	empty := AggregateReactionDamageImpact([]domain.ReactionTimelineEvent{{Reaction: "not_a_reaction", Damage: 1}}, nil, 0, now)
	if len(empty.Items) != 0 {
		t.Fatalf("invalid-only events = %+v", empty.Items)
	}
	zero := finalizeReactionDamageImpact([]ReactionDamageImpactItem{{Reaction: first, TotalDamage: -5}}, 0, now)
	if zero.Items[0].DamageSharePct != 0 {
		t.Fatalf("negative damage share = %v", zero.Items[0].DamageSharePct)
	}
	if got := finalizeReactionDamageImpact(nil, 0, now); got.Items == nil {
		t.Fatalf("nil items should become empty slice")
	}
}

func TestAggregateMeReactionDamageImpact(t *testing.T) {
	validFirst := string(domain.ReactionSteamBurst)
	validSecond := string(domain.ReactionOverheat)
	now := time.Date(2026, 11, 30, 12, 0, 0, 0, time.UTC)
	resp := AggregateMeReactionDamageImpact(
		[]meDamageRow{{Reaction: validFirst, TotalDamage: 120, Events: 3}, {Reaction: "invalid", TotalDamage: 999, Events: 9}},
		map[string]int64{validFirst: 2, validSecond: 1, "invalid": 9, "zero": 0}, 5, now)
	if resp.WindowDays != 30 || resp.ExcludedOldBattles != 5 || len(resp.Items) != 2 {
		t.Fatalf("resp = %+v", resp)
	}
	if resp.Items[0].Reaction != validFirst || resp.Items[0].TotalDamage != 120 || resp.Items[0].Events != 3 || resp.Items[0].Count != 2 || resp.Items[0].DamageSharePct != 100 {
		t.Fatalf("damaged item = %+v", resp.Items[0])
	}
	if resp.Items[1].Reaction != validSecond || resp.Items[1].Count != 1 || resp.Items[1].DamageSharePct != 0 {
		t.Fatalf("count-only item = %+v", resp.Items[1])
	}
	tie := finalizeMeReactionDamageImpact([]MeReactionDamageImpactItem{
		{Reaction: "z", TotalDamage: 10}, {Reaction: "a", TotalDamage: 10}, {Reaction: "b", TotalDamage: 20},
	}, 0, now)
	if tie.Items[0].Reaction != "b" || tie.Items[1].Reaction != "a" || tie.Items[2].Reaction != "z" {
		t.Fatalf("tie sort = %+v", tie.Items)
	}
	if got := finalizeMeReactionDamageImpact(nil, 0, now); got.Items == nil {
		t.Fatalf("nil items should become empty slice")
	}
}

func TestRecModelKeyInsightAndEmpty(t *testing.T) {
	model := recModel()
	if model.Name != "rules" || model.Kind != "rule_based" || model.Version != recSchemaVersion {
		t.Fatalf("model = %+v", model)
	}
	k1 := recUserKey("impact", 42)
	if len(k1) != 32 || k1 != recUserKey("impact", 42) || k1 == recUserKey("impact", 43) || k1 == recUserKey("rec", 42) {
		t.Fatalf("user key = %s", k1)
	}
	ins := recInsight("id", "head", "/route", "go", nil, nil)
	if ins.Basis == nil || ins.CTA.Params == nil || len(ins.Basis) != 0 || len(ins.CTA.Params) != 0 || ins.Confidence != "rule_based" || !reflect.DeepEqual(ins.Model, model) {
		t.Fatalf("insight = %+v", ins)
	}
	if e := recEmpty("NO_HISTORY", "无战报"); e == nil || e.Code != "NO_HISTORY" || e.Message != "无战报" {
		t.Fatalf("empty = %+v", e)
	}
}

func TestAdviceEmptyAndNames(t *testing.T) {
	a := adviceEmpty("NO_DATA", "fire", "等战报")
	if a.Badge != "AI" || a.Element != "fire" || a.EmptyReason == nil || a.EmptyReason.Code != "NO_DATA" || a.EmptyReason.Message != "等战报" || a.Evidence == nil {
		t.Fatalf("advice = %+v", a)
	}
	cfg := GameConfig{
		Skills:    []domain.SeedSkill{{ID: 1, Name: "烈焰斩"}},
		Composite: []domain.SeedSkill{{ID: 2, Name: "冰封"}},
		Equipment: []domain.SeedEquipment{{ID: 10, Name: "火之刃"}},
	}
	c, r := adviceNames(cfg, "skill", 1, 2)
	if c != "烈焰斩" || r != "冰封" {
		t.Fatalf("skill names = %q %q", c, r)
	}
	c, r = adviceNames(cfg, "equipment", 10, 99)
	if c != "火之刃" || r != "" {
		t.Fatalf("equipment names = %q %q", c, r)
	}
}

func TestEqNameAndColdStartRecommendations(t *testing.T) {
	cfg := GameConfig{
		Version:    "v-test",
		Skills:     []domain.SeedSkill{{ID: 1, Name: "主动", Kind: "active"}},
		SkillRules: domain.DefaultSkillRules(),
		Equipment: []domain.SeedEquipment{
			{ID: 10, Name: "战刃"},
			{ID: 11, Name: "护甲"},
		},
		Gems: []domain.SeedGem{{ID: 20, Name: "暴击石", Attr: "crit", Descr: "提升暴击"}},
	}
	if eqName(cfg, 10) != "战刃" || eqName(cfg, 99) != "装备 99" {
		t.Fatalf("eqName mismatch")
	}
	s := &Service{}
	cs := s.coldStartRecommendations(map[string]any{
		"skills":    map[string]any{"1": map[string]any{"id": 1, "name": "主动", "level": 1}},
		"equipment": []int{10, 11},
	}, cfg, "v-test", 0)
	if cs == nil || cs.BasedOn != "rule_only" || len(cs.Candidates) < 2 {
		t.Fatalf("cold start = %+v", cs)
	}
	// 固化输出结构：候选 id、名称全部来自真实配置，不编造。
	b, err := json.Marshal(cs)
	if err != nil || !strings.Contains(string(b), "战刃") || !strings.Contains(string(b), "暴击石") {
		t.Fatalf("cold start json = %s err=%v", b, err)
	}
}

func TestEquipmentPayloadHelpers(t *testing.T) {
	if id, ok := equipmentPayloadID("equipment_12"); !ok || id != 12 {
		t.Fatalf("valid id = %d %v", id, ok)
	}
	for _, key := range []string{"equipment_", "equipment_0", "equipment_-1", "equipment_x", "skill_1", ""} {
		if id, ok := equipmentPayloadID(key); ok || id != 0 {
			t.Fatalf("invalid key %q = %d %v", key, id, ok)
		}
	}
	if !isEquipmentPayloadKey("equipment_7") || isEquipmentPayloadKey("skill_7") {
		t.Fatalf("isEquipmentPayloadKey mismatch")
	}
}

func TestCloneNilCollections(t *testing.T) {
	if cloneStringIntMap(nil) != nil || cloneShopItems(nil) != nil || cloneTaskConfigs(nil) != nil || cloneSignInCalendar(nil) != nil {
		t.Fatalf("nil clone should be nil")
	}
	src := map[string]int{"a": 1}
	cp := cloneStringIntMap(src)
	cp["a"] = 2
	if src["a"] != 1 {
		t.Fatalf("cloneStringIntMap is not deep")
	}
}
