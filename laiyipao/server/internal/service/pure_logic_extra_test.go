// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

func TestRecomputeModeHelpers(t *testing.T) {
	for _, m := range RecomputeModes {
		if !ValidRecomputeMode(m) {
			t.Fatalf("ValidRecomputeMode(%q) = false", m)
		}
	}
	if ValidRecomputeMode("bogus") {
		t.Fatalf("bogus mode should be invalid")
	}
	if StrictnessOf(RecomputeOff) != 0 || StrictnessOf(RecomputeShadow) != 1 || StrictnessOf(RecomputeEnforce) != 2 || StrictnessOf("bogus") != -1 {
		t.Fatalf("StrictnessOf mismatch")
	}
	if g := NewRecomputeGate("bogus", nil); g.Mode() != RecomputeOff {
		t.Fatalf("invalid mode gate = %s", g.Mode())
	}
	if g := NewRecomputeGate(RecomputeEnforce, nil); g.Mode() != RecomputeEnforce {
		t.Fatalf("enforce gate = %s", g.Mode())
	}
}

func TestRecomputeGateDecisions(t *testing.T) {
	ctx := context.Background()
	now := time.Date(2026, 11, 30, 12, 0, 0, 0, time.UTC)

	off := NewRecomputeGate(RecomputeOff, nil)
	if d := off.Decide(ctx, now, ScopeEngine); d.Compute || d.Enforce || d.Reason == "" {
		t.Fatalf("off decision = %+v", d)
	}
	shadow := NewRecomputeGate(RecomputeShadow, nil)
	if d := shadow.Decide(ctx, now, ScopeEngine); !d.Compute || d.Enforce || d.Mode != RecomputeShadow || d.Demoted {
		t.Fatalf("shadow decision = %+v", d)
	}
	enforce := NewRecomputeGate(RecomputeEnforce, nil)
	if d := enforce.Decide(ctx, now, ScopeEngine); !d.Compute || !d.Enforce || d.Mode != RecomputeEnforce {
		t.Fatalf("enforce decision = %+v", d)
	}
	if d := enforce.Decide(ctx, now, ScopeSkills); !d.Enforce || d.Mode != RecomputeEnforce {
		t.Fatalf("skips scope decision = %+v", d)
	}
}

func TestRecomputeGateBreaker(t *testing.T) {
	ctx := context.Background()
	now := time.Date(2026, 11, 30, 12, 0, 0, 0, time.UTC)
	rate := func(mismatch, total int, err error) func(context.Context, time.Time) (int, int, error) {
		return func(context.Context, time.Time) (int, int, error) { return mismatch, total, err }
	}

	tripped := NewRecomputeGate(RecomputeEnforce, rate(30, 1000, nil))
	d := tripped.Decide(ctx, now, ScopeEngine)
	if !d.Demoted || d.Mode != RecomputeShadow || !d.Compute || d.Enforce || d.Reason == "" {
		t.Fatalf("tripped decision = %+v", d)
	}
	if demoted, reason, at := tripped.Demoted(ScopeEngine); !demoted || reason == "" || !at.Equal(now) {
		t.Fatalf("demoted state = %v %q %v", demoted, reason, at)
	}
	if got := tripped.EffectiveMode(ScopeEngine); got != RecomputeShadow {
		t.Fatalf("effective engine mode = %s", got)
	}
	if got := tripped.EffectiveMode(ScopeSkills); got != RecomputeEnforce {
		t.Fatalf("effective skills mode = %s", got)
	}

	// S 段永不熔断：同一份超阈值统计也不能降级它。
	skills := NewRecomputeGate(RecomputeEnforce, rate(30, 1000, nil))
	if ds := skills.Decide(ctx, now, ScopeSkills); ds.Demoted || ds.Mode != RecomputeEnforce || !ds.Enforce {
		t.Fatalf("skills should not demote: %+v", ds)
	}
	// 样本不足 / 查询失败都不熔断。
	low := NewRecomputeGate(RecomputeEnforce, rate(10, 10, nil))
	if dl := low.Decide(ctx, now, ScopeEngine); dl.Demoted || dl.Mode != RecomputeEnforce {
		t.Fatalf("low sample demoted: %+v", dl)
	}
	failed := NewRecomputeGate(RecomputeEnforce, rate(0, 0, errors.New("db down")))
	if df := failed.Decide(ctx, now, ScopeEngine); df.Demoted || df.Mode != RecomputeEnforce {
		t.Fatalf("failed rate demoted: %+v", df)
	}
	if trip, _ := evaluateBreaker(199, 100, 200, 20); trip {
		t.Fatalf("insufficient samples should not trip")
	}
	if trip, reason := evaluateBreaker(1000, 30, 200, 20); !trip || reason == "" {
		t.Fatalf("3%% rate should trip: %v %q", trip, reason)
	}
	if trip, _ := evaluateBreaker(1000, 20, 200, 20); trip {
		t.Fatalf("rate exactly at limit should not trip")
	}
}

func TestRecomputeRecordMismatchFields(t *testing.T) {
	r := &RecomputeRecord{}
	if got := r.MismatchFields(); got == nil || len(got) != 0 {
		t.Fatalf("nil fields = %v", got)
	}
	r.MismatchedFields = []string{"score"}
	if got := r.MismatchFields(); len(got) != 1 || got[0] != "score" {
		t.Fatalf("fields = %v", got)
	}
}

func TestGemRollingHelpers(t *testing.T) {
	if v, err := randBelow(0); err == nil || v != 0 {
		t.Fatalf("randBelow(0) = %d %v", v, err)
	}
	for i := 0; i < 20; i++ {
		v, err := randBelow(5)
		if err != nil || v < 0 || v >= 5 {
			t.Fatalf("randBelow(5) = %d %v", v, err)
		}
	}
	if len(domain.GemQualities) == 0 || len(domain.SeedGemAffixes) == 0 {
		t.Fatalf("domain gem tables must not be empty")
	}
	q, err := rollQuality()
	if err != nil || q == "" {
		t.Fatalf("rollQuality = %q %v", q, err)
	}
	gemID := domain.SeedGemAffixes[0].GemID
	rows, err := rollGemAffixes(gemID, 1)
	if err != nil || len(rows) != 1 || rows[0].Affix == "" {
		t.Fatalf("rollGemAffixes = %+v %v", rows, err)
	}
	if _, err := rollGemAffixes(gemID, 1000); err == nil {
		t.Fatalf("oversized affix count should fail")
	}
	scaled := scaleAffixesByQuality([]gemAffixRow{
		{Affix: "element_cap", Value: 1000},
		{Affix: rows[0].Affix, Value: 1000},
	}, q)
	if len(scaled) != 2 || scaled[0].Value != 1000 {
		t.Fatalf("scaled = %+v", scaled)
	}
}

func TestSynthesizeGuardClauses(t *testing.T) {
	s := &Service{}
	ctx := context.Background()
	if _, err := s.SynthesizeSkills(ctx, 1, 0, 2); !errors.Is(err, ErrBadInput) {
		t.Fatalf("bad material id: %v", err)
	}
	if _, err := s.SynthesizeSkills(ctx, 1, 3, 3); !errors.Is(err, ErrBadInput) {
		t.Fatalf("same material: %v", err)
	}
}

func TestPlayerAccountGuardClauses(t *testing.T) {
	s := &Service{}
	ctx := context.Background()
	if _, err := s.Login(ctx, "", "password123"); !errors.Is(err, ErrBadInput) {
		t.Fatalf("empty username: %v", err)
	}
	if _, err := s.Login(ctx, "player", ""); !errors.Is(err, ErrBadInput) {
		t.Fatalf("empty password: %v", err)
	}
	if err := s.UpdateNickname(ctx, 1, ""); !errors.Is(err, ErrBadInput) {
		t.Fatalf("empty nickname: %v", err)
	}
	if err := s.UpdateNickname(ctx, 1, strings.Repeat("名", MaxNicknameLen+1)); !errors.Is(err, ErrBadInput) {
		t.Fatalf("long nickname: %v", err)
	}
	if err := s.UpgradeGuestAccount(ctx, 1, "", "password123"); !errors.Is(err, ErrBadInput) {
		t.Fatalf("empty upgrade username: %v", err)
	}
	if err := s.UpgradeGuestAccount(ctx, 1, "bad name", "password123"); !errors.Is(err, ErrBadInput) {
		t.Fatalf("username with whitespace: %v", err)
	}
	if err := s.UpgradeGuestAccount(ctx, 1, strings.Repeat("u", maxUsernameLen+1), "password123"); !errors.Is(err, ErrBadInput) {
		t.Fatalf("long upgrade username: %v", err)
	}
	if err := s.UpgradeGuestAccount(ctx, 1, "goodname", "short"); !errors.Is(err, ErrBadInput) {
		t.Fatalf("short upgrade password: %v", err)
	}
}

func TestCloneHelpersAreDeep(t *testing.T) {
	m := map[string]int{"a": 1}
	cm := cloneStringIntMap(m)
	cm["a"] = 2
	if m["a"] != 1 {
		t.Fatalf("cloneStringIntMap is shallow")
	}
	items := []shopItem{{Price: map[string]int{"p": 1}, Payload: map[string]int{"x": 1}}}
	ci := cloneShopItems(items)
	ci[0].Price["p"] = 9
	if items[0].Price["p"] != 1 {
		t.Fatalf("cloneShopItems is shallow")
	}
	cfgs := []taskConfig{{Reward: map[string]int{"r": 1}}}
	cc := cloneTaskConfigs(cfgs)
	cc[0].Reward["r"] = 9
	if cfgs[0].Reward["r"] != 1 {
		t.Fatalf("cloneTaskConfigs is shallow")
	}
	days := []SignInCalendarDay{{Reward: map[string]int{"d": 1}}}
	cd := cloneSignInCalendar(days)
	cd[0].Reward["d"] = 9
	if days[0].Reward["d"] != 1 {
		t.Fatalf("cloneSignInCalendar is shallow")
	}
}
