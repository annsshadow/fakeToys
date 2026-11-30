// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"encoding/json"
	"errors"
	"reflect"
	"strings"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/domain"
)

// 纯函数分支测试：只覆盖不需要外部服务的真实规则分支，
// 不通过 mock 假调用凑覆盖率。

func TestSliceLeaderboardCapsAndCapacity(t *testing.T) {
	all := make([]LeaderboardEntry, 5)
	for i := range all {
		all[i] = LeaderboardEntry{UserID: int64(i + 1), Score: int64(i)}
	}
	for _, tc := range []struct {
		limit int
		want  int
	}{
		{limit: 0, want: 0},
		{limit: 2, want: 2},
		{limit: 5, want: 5},
		{limit: 99, want: 5},
	} {
		got := sliceLeaderboard(all, tc.limit)
		if len(got) != tc.want || cap(got) != tc.want {
			t.Errorf("sliceLeaderboard(limit=%d) len=%d cap=%d, want %d/%d", tc.limit, len(got), cap(got), tc.want, tc.want)
		}
	}
}

func TestLeaderboardSQLHelpers(t *testing.T) {
	for _, tc := range []struct {
		kind, column, participation, order string
	}{
		{kind: "stage", column: "clear_stage_max", participation: "clear_stage_max > 0", order: "DESC"},
		{kind: "efficiency", column: "min_power_clear_ever", participation: "min_power_clear_ever > 0", order: "ASC"},
		{kind: "power", column: "level_exp", participation: "", order: "DESC"},
		{kind: "unknown", column: "level_exp", participation: "", order: "DESC"},
	} {
		col, part := leaderboardScoreColumn(tc.kind)
		if col != tc.column || part != tc.participation {
			t.Errorf("leaderboardScoreColumn(%q) = %q, %q; want %q, %q", tc.kind, col, part, tc.column, tc.participation)
		}
		if got := leaderboardOrderSQL(tc.kind); got != tc.order {
			t.Errorf("leaderboardOrderSQL(%q) = %q, want %q", tc.kind, got, tc.order)
		}
		sql := leaderboardScoresSQL(tc.kind)
		wantSQL := "SELECT user_id, " + tc.column + "::bigint AS score FROM user_progress"
		if tc.participation != "" {
			wantSQL += " WHERE " + tc.participation
		}
		if sql != wantSQL {
			t.Errorf("leaderboardScoresSQL(%q) = %q, want %q", tc.kind, sql, wantSQL)
		}
	}
}

func TestOfflineRewardFor(t *testing.T) {
	now := time.Date(2026, 11, 30, 12, 0, 0, 0, time.UTC)
	cfg := config.Config{OfflineCapHours: 10, OfflineCoinPerHour: 600}
	s := &Service{}
	cfg.OfflineCapHours = 0
	s.ReloadConfig(cfg)

	coin, elapsed := s.offlineRewardFor(now.Add(-2*time.Hour), now)
	if coin != 1200 || elapsed != 2*time.Hour {
		t.Errorf("2h uncapped = %d, %v; want 1200, 2h", coin, elapsed)
	}
	coin, elapsed = s.offlineRewardFor(now.Add(time.Hour), now)
	if coin != 0 || elapsed != 0 {
		t.Errorf("clock rollback = %d, %v; want 0, 0", coin, elapsed)
	}

	cfg.OfflineCapHours = 1
	s.ReloadConfig(cfg)
	coin, elapsed = s.offlineRewardFor(now.Add(-10*time.Hour), now)
	if coin != 600 || elapsed != time.Hour {
		t.Errorf("10h capped = %d, %v; want 600, 1h", coin, elapsed)
	}

	cfg.OfflineCapHours = 0
	cfg.OfflineCoinPerHour = 0
	s.ReloadConfig(cfg)
	coin, elapsed = s.offlineRewardFor(now.Add(-2*time.Hour), now)
	if coin != 0 || elapsed != 2*time.Hour {
		t.Errorf("zero rate = %d, %v; want 0, 2h", coin, elapsed)
	}
}

func TestParseReplayReactionTimeline(t *testing.T) {
	valid := []byte(`{"schema_version":"reaction-timeline-v1","events":[{"wave":1,"tick":2,"reaction":"overheat","enemy_uid":3,"damage":4}],"truncated":true,"total":5}`)
	tl := parseReplayReactionTimeline(valid)
	if tl.SchemaVersion != domain.ReactionTimelineSchemaVersion || len(tl.Events) != 1 || !tl.Truncated || tl.Total != 5 {
		t.Fatalf("valid timeline = %+v", tl)
	}
	if tl.Events[0].Reaction != "overheat" || tl.Events[0].EnemyUID != 3 || tl.Events[0].Damage != 4 {
		t.Errorf("valid event = %+v", tl.Events[0])
	}

	for _, raw := range [][]byte{
		nil, []byte("  "), []byte("null"), []byte("not json"), []byte(`{"schema_version":"other","events":[]}`),
		[]byte(`{"schema_version":"reaction-timeline-v1","events":[{"wave":0,"tick":1,"reaction":"x","enemy_uid":1,"damage":1}]}`),
		[]byte(`{"schema_version":"reaction-timeline-v1","events":[{"wave":1,"tick":-1,"reaction":"x","enemy_uid":1,"damage":1}]}`),
		[]byte(`{"schema_version":"reaction-timeline-v1","events":[{"wave":1,"tick":1,"reaction":"","enemy_uid":1,"damage":1}]}`),
		[]byte(`{"schema_version":"reaction-timeline-v1","events":[{"wave":1,"tick":1,"reaction":"x","enemy_uid":0,"damage":1}]}`),
		[]byte(`{"schema_version":"reaction-timeline-v1","events":[{"wave":1,"tick":1,"reaction":"x","enemy_uid":1,"damage":-1}]}`),
	} {
		empty := parseReplayReactionTimeline(raw)
		if empty.SchemaVersion != domain.ReactionTimelineSchemaVersion || len(empty.Events) != 0 {
			t.Errorf("parseReplayReactionTimeline(%q) = %+v, want honest empty", raw, empty)
		}
	}
	noEvents := parseReplayReactionTimeline([]byte(`{"schema_version":"reaction-timeline-v1","truncated":false,"total":0}`))
	if noEvents.Events == nil || len(noEvents.Events) != 0 {
		t.Errorf("missing events should be non-nil empty slice: %+v", noEvents)
	}
}

func TestParseCardPicksAndParseInt64(t *testing.T) {
	if got := parseCardPicks(""); got != nil {
		t.Errorf("parseCardPicks(empty) = %v, want nil", got)
	}
	if got := parseCardPicks(" 1, x ,3,, -2 "); !reflect.DeepEqual(got, []int{1, 3, -2}) {
		t.Errorf("parseCardPicks(dirty) = %v, want [1 3 -2]", got)
	}
	if v, err := parseInt64("123"); err != nil || v != 123 {
		t.Errorf("parseInt64(123) = %d, %v", v, err)
	}
	if _, err := parseInt64("nope"); err == nil {
		t.Error("parseInt64(nope) must error")
	}
}

func TestJoinCommaAndToInt64Pure(t *testing.T) {
	if got := joinComma(nil); got != "" {
		t.Errorf("joinComma(nil) = %q", got)
	}
	if got := joinComma([]string{"a", "b", "c"}); got != "a, b, c" {
		t.Errorf("joinComma = %q", got)
	}
	for _, tc := range []struct {
		in   any
		want int64
		ok   bool
	}{
		{in: float64(12.9), want: 12, ok: true},
		{in: 7, want: 7, ok: true},
		{in: int64(-3), want: -3, ok: true},
		{in: json.Number("42"), want: 42, ok: true},
		{in: json.Number("bad"), want: 0, ok: false},
		{in: "42", want: 0, ok: false},
	} {
		got, ok := toInt64(tc.in)
		if got != tc.want || ok != tc.ok {
			t.Errorf("toInt64(%v) = %d, %t; want %d, %t", tc.in, got, ok, tc.want, tc.ok)
		}
	}
}

func TestDedupPositiveAndGeneratedPowerLevel(t *testing.T) {
	if got := dedupPositive([]int64{0, 3, -1, 3, 2, 4}); !reflect.DeepEqual(got, []int64{3, 2, 4}) {
		t.Errorf("dedupPositive = %v, want [3 2 4]", got)
	}
	if got := dedupPositive(nil); len(got) != 0 {
		t.Errorf("dedupPositive(nil) = %v", got)
	}
	if got := GeneratedPowerLevel(-100).ID; got != 1 {
		t.Errorf("GeneratedPowerLevel(-100).ID = %d, want 1", got)
	}
	if got := GeneratedPowerLevel(2000000).ID; got != domain.TotalLevels {
		t.Errorf("GeneratedPowerLevel(huge).ID = %d, want %d", got, domain.TotalLevels)
	}
	if got := GeneratedPowerLevel(10000).ID; got != 50 {
		t.Errorf("GeneratedPowerLevel(10000).ID = %d, want 50", got)
	}
}

func TestChallengeInputValidation(t *testing.T) {
	if got, err := challengeSeedValue("0"); err != nil || got != 0 {
		t.Errorf("seed 0 = %d, %v", got, err)
	}
	if got, err := challengeSeedValue("9223372036854775807"); err != nil || got != 9223372036854775807 {
		t.Errorf("seed max = %d, %v", got, err)
	}
	for _, s := range []string{"", "-1", "abc", "9223372036854775808"} {
		if _, err := challengeSeedValue(s); !errors.Is(err, domain.ErrInvalidField) {
			t.Errorf("challengeSeedValue(%q) error = %v, want ErrInvalidField", s, err)
		}
	}
	valid := ChallengeInput{Seed: "1", DurationMs: 1000, HPLeftPct: 50, ReplayHash: "abc"}
	if err := ValidateChallengeInput(valid); err != nil {
		t.Errorf("valid input rejected: %v", err)
	}
	cases := []ChallengeInput{
		{Seed: "bad", DurationMs: 1000, HPLeftPct: 50},
		{Seed: "1", DurationMs: 0, HPLeftPct: 50},
		{Seed: "1", DurationMs: MaxChallengeDurationMs + 1, HPLeftPct: 50},
		{Seed: "1", DurationMs: 1000, HPLeftPct: -1},
		{Seed: "1", DurationMs: 1000, HPLeftPct: 101},
		{Seed: "1", DurationMs: 1000, HPLeftPct: 50, ReplayHash: string(make([]byte, 65))},
		{Seed: "1", DurationMs: 1000, HPLeftPct: 50, ReplaySkills: string(make([]byte, domain.ReplaySkillsMaxLen+1))},
	}
	for i, in := range cases {
		if err := ValidateChallengeInput(in); !errors.Is(err, domain.ErrInvalidField) {
			t.Errorf("invalid case %d error = %v, want ErrInvalidField", i, err)
		}
	}
}

func TestTrimAdminKeywordAndFormatHelpers(t *testing.T) {
	if got, err := trimAdminKeyword("  hello  "); err != nil || got != "hello" {
		t.Errorf("trimAdminKeyword = %q, %v", got, err)
	}
	long := string(make([]rune, MaxAdminKeywordLen+1))
	if _, err := trimAdminKeyword(long); !errors.Is(err, ErrBadInput) {
		t.Errorf("long keyword error = %v, want ErrBadInput", err)
	}
	if got := formatRewardText(nil); got != "" {
		t.Errorf("formatRewardText(nil) = %q", got)
	}
	got := formatRewardText(map[string]int{"coin": 100, "gem": 5, "energy": 2, "keys": 1, "zzz": 9})
	if got != "coin:100 gem:5 energy:2 keys:1 zzz:9" {
		t.Errorf("formatRewardText = %q", got)
	}
	if got := formatNullableTime(nil); got != "" {
		t.Errorf("formatNullableTime(nil) = %q", got)
	}
	ts := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)
	if got := formatNullableTime(&ts); got != ts.Format(time.RFC3339) {
		t.Errorf("formatNullableTime = %q", got)
	}
	if got := nullableID(nil); got != "" {
		t.Errorf("nullableID(nil) = %q", got)
	}
	id := int64(42)
	if got := nullableID(&id); got != "42" {
		t.Errorf("nullableID = %q", got)
	}
}

func TestToIntMapRewardValidationAndRandomCode(t *testing.T) {
	if m, ok := toIntMap(map[string]int{"coin": 3}); !ok || !reflect.DeepEqual(m, map[string]int{"coin": 3}) {
		t.Errorf("toIntMap(map[string]int) = %v, %t", m, ok)
	}
	if m, ok := toIntMap(map[string]any{"gem": float64(5)}); !ok || !reflect.DeepEqual(m, map[string]int{"gem": 5}) {
		t.Errorf("toIntMap(map[string]any) = %v, %t", m, ok)
	}
	for _, bad := range []any{
		map[string]int{"coin": -1},
		map[string]any{"coin": -1},
		map[string]any{"coin": "bad"},
		"not a map",
	} {
		if _, ok := toIntMap(bad); ok {
			t.Errorf("toIntMap(%v) should fail", bad)
		}
	}
	for _, currency := range []string{"coin", "gem", "energy", "revive_token", "equipment_5"} {
		if !validWalletCurrency(currency) {
			t.Errorf("validWalletCurrency(%q) should be true", currency)
		}
	}
	if validWalletCurrency("unknown_currency") {
		t.Error("validWalletCurrency should reject unknown key")
	}
	for _, currency := range []string{"coin", "revive_token"} {
		if !redeemRewardCurrencyOK(currency) {
			t.Errorf("redeemRewardCurrencyOK(%q) should be true", currency)
		}
	}
	if redeemRewardCurrencyOK("equipment_5") {
		t.Error("redeem path must reject equipment payload key")
	}
	if err := validateRedeemReward(map[string]int{"coin": 1}); err != nil {
		t.Errorf("valid reward rejected: %v", err)
	}
	if err := validateRedeemReward(map[string]int{"equipment_5": 1}); !errors.Is(err, ErrBadInput) {
		t.Errorf("unknown currency error = %v, want ErrBadInput", err)
	}
	for _, reward := range []map[string]int{{"coin": 0}, {"coin": -1}} {
		if err := validateRedeemReward(reward); !errors.Is(err, ErrBadInput) {
			t.Errorf("validateRedeemReward(%v) error = %v, want ErrBadInput", reward, err)
		}
	}
	code, err := randomRedeemCode(12)
	if err != nil || len(code) != 12 {
		t.Fatalf("randomRedeemCode = %q, %v", code, err)
	}
	for _, r := range code {
		if !strings.ContainsRune(redeemCodeAlphabet, r) {
			t.Errorf("random code contains unexpected rune %q", r)
		}
	}
}
