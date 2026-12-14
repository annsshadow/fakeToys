// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"reflect"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// 第二轮构筑快照纯函数测试：全部为真实规则分支，无 mock 假调用。

func TestPureBuildElementsVariants(t *testing.T) {
	tests := []struct {
		name  string
		build map[string]any
		want  []string
	}{
		{name: "nil build", build: nil, want: nil},
		{name: "elements string slice", build: map[string]any{"elements": []string{"fire", "ice"}}, want: []string{"fire", "ice"}},
		{name: "elements any slice ignored", build: map[string]any{"elements": []any{"fire", 3}}, want: nil},
		{name: "skill ids fallback", build: map[string]any{"skill_ids": []int{1, 2}}, want: nil},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			got := buildElements(tc.build)
			if !reflect.DeepEqual(got, tc.want) {
				t.Errorf("buildElements(%v) = %v, want %v", tc.build, got, tc.want)
			}
		})
	}
}

func TestPureComputePowerParsesBuildSnapshot(t *testing.T) {
	empty := computePower(map[string]any{})
	withSkills := computePower(map[string]any{"skills": map[string]any{
		"1": map[string]any{"level": 10},
		"2": map[string]any{"level": 5},
	}})
	if withSkills <= empty {
		t.Errorf("leveled skills should increase power: empty=%d withSkills=%d", empty, withSkills)
	}
	withNodes := computePower(map[string]any{
		"skills":        map[string]any{"1": map[string]any{"level": 10}},
		"mastery_nodes": []int{1, 2, 3},
	})
	if withNodes <= 0 {
		t.Errorf("mastery nodes should produce a valid power: %d", withNodes)
	}
	bad := computePower(map[string]any{
		"skills":        map[string]any{"bad": map[string]any{"level": 10}, "1": map[string]any{"level": "oops"}},
		"mastery_nodes": "not a slice",
	})
	if bad < 0 {
		t.Errorf("bad shapes must not produce negative power: %d", bad)
	}
}

func TestPureComputeRatingWithMasteryAndBadShapes(t *testing.T) {
	base := computeRating(map[string]any{"elements": []string{"fire"}}, 0)
	withNodes := computeRating(map[string]any{
		"elements":      []string{"fire", "ice"},
		"mastery_nodes": []int{1, 2, 3},
	}, 10)
	if reflect.DeepEqual(base, withNodes) {
		t.Errorf("mastery nodes and extra elements should change build rating: %+v", withNodes)
	}
	bad := computeRating(map[string]any{
		"elements":      []any{"fire", 3},
		"mastery_nodes": "not a slice",
	}, -1)
	if bad.Total < 0 {
		t.Errorf("bad shapes must not produce negative rating: %+v", bad)
	}
}

func TestPurePeriodStartBusinessTimezone(t *testing.T) {
	loc := businessLocation
	now := time.Date(2026, 11, 29, 23, 30, 0, 0, time.UTC) //  Asia/Shanghai 11-30 07:30
	daily := periodStart(now, "daily")
	if !daily.Equal(time.Date(2026, 11, 30, 0, 0, 0, 0, loc)) {
		t.Errorf("daily periodStart = %v, want business midnight 11-30", daily)
	}
	weekly := periodStart(now, "weekly")
	if weekly.After(daily) || weekly.Hour() != 0 || weekly.Weekday() != time.Monday {
		t.Errorf("weekly periodStart = %v, should be Monday of/before %v", weekly, daily)
	}
	epoch := periodStart(now, "achievement")
	if !epoch.Equal(achievementEpoch) {
		t.Errorf("achievement periodStart = %v, want %v", epoch, achievementEpoch)
	}
}

func TestPureTaskScopesAndResultHelpers(t *testing.T) {
	for _, scope := range TaskScopes {
		if !ValidTaskScope(scope) {
			t.Errorf("ValidTaskScope(%q) = false for declared scope", scope)
		}
	}
	if ValidTaskScope("bogus") {
		t.Error("bogus scope should be invalid")
	}
	if resultStr(true) != "win" || resultStr(false) != "lose" {
		t.Errorf("resultStr = %q/%q", resultStr(true), resultStr(false))
	}
	if boolToInt(true) != 1 || boolToInt(false) != 0 {
		t.Errorf("boolToInt = %d/%d", boolToInt(true), boolToInt(false))
	}
}

func TestPureConfigJSONPartsAndVersion(t *testing.T) {
	svc := &Service{}
	prefix, suffix, err := svc.buildConfigJSONParts(context.Background(), false)
	if err != nil || len(prefix) == 0 || len(suffix) == 0 {
		t.Fatalf("buildConfigJSONParts(false) = %d/%d bytes, %v", len(prefix), len(suffix), err)
	}
	prefix2, suffix2, err := svc.buildConfigJSONParts(context.Background(), true)
	if err != nil || len(prefix2) == 0 || len(suffix2) == 0 {
		t.Fatalf("buildConfigJSONParts(true) = %d/%d bytes, %v", len(prefix2), len(suffix2), err)
	}
	if len(prefix2) == 0 || len(suffix2) == 0 {
		t.Error("requireLogin variant must still produce valid config bytes")
	}
	cfg := staticConfig()
	v1 := configVersionHash(cfg)
	if len(v1) != 16 || v1 != configVersionHash(cfg) {
		t.Errorf("configVersionHash = %q, want stable 16 hex chars", v1)
	}
	cfg.ScoreRules.PerDamageUnit++
	if v1 == configVersionHash(cfg) {
		t.Error("config version must change when content changes")
	}
}

func TestPureMarshalHelpers(t *testing.T) {
	m := orEmptyMap(nil)
	if m == nil || len(m) != 0 {
		t.Errorf("orEmptyMap(nil) = %v", m)
	}
	s := orEmptySlice[int](nil)
	if s == nil || len(s) != 0 {
		t.Errorf("orEmptySlice(nil) = %v", s)
	}
	keep := map[string]int{"a": 1}
	if got := orEmptyMap(keep); got["a"] != 1 {
		t.Errorf("orEmptyMap non-nil = %v", got)
	}
	b, err := marshalJSON(map[string]int{"a": 1})
	if err != nil || string(b) != "{\"a\":1}" {
		t.Errorf("marshalJSON = %s, %v", b, err)
	}
	if _, err := marshalJSON(make(chan int)); err == nil {
		t.Error("unsupported type must fail loudly")
	}
}

func TestPureAttackerDefaultsAndCaps(t *testing.T) {
	a := attackerFromParts(buildParts{maxStage: -5})
	if a.Attack < domain.DefaultAttacker().Attack {
		t.Errorf("negative stage must not reduce attack below default: %+v", a)
	}
	huge := attackerFromParts(buildParts{maxStage: 100000, masteryNodes: make([]int, 500)})
	if huge.ElementCap > domain.MaxElementCap || huge.ElementCoefPermille > domain.DefaultAttacker().ElementCoefPermille+600 {
		t.Errorf("element caps breached: %+v", huge)
	}
	if huge.ReactionMultPermille > domain.DefaultAttacker().ReactionMultPermille+800 || huge.ReactionTier > 4 {
		t.Errorf("reaction caps breached: %+v", huge)
	}
}
