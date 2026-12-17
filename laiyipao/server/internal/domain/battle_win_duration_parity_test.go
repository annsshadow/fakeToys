// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import "testing"

// 「通关」的最短时长判据必须与通关定义同源：击杀 + 漏怪 = 总怪数。
//
// 缺陷：最短时长检查写的是 `Kills >= MaxKillsFor(gl)`，而 Win 判定是
// `Kills + Leaked >= MaxKills`。漏过一只的通关不属于前者，于是
// 1 秒的假通关（38 杀 + 1 漏，第 1 关共 39 只）绕过检查被接受。
func TestMinDurationUsesSameWinCriterion(t *testing.T) {
	gl := GenerateLevel(1)
	maxKills := MaxKillsFor(gl)
	if maxKills < 2 {
		t.Fatalf("第 1 关敌人太少（%d），用例前提不成立", maxKills)
	}
	short := func() SettleInput {
		in := baseInput(gl)
		in.Result = "win"
		in.DurationMs = 1000 // < antiCheatLimits() 的 5000ms
		in.Shots = legalShots(gl, in.DurationMs)
		in.Hits = in.Shots / 2
		in.Reactions = 0
		return in
	}

	// 对照（既有行为）：全部击杀、零漏怪 → 被 ErrTooShort 拒绝。
	in := short()
	in.Kills, in.Leaked = maxKills, 0
	settleErr(t, gl, in, ErrTooShort)

	// 缺陷场景：少杀一只、漏过一只，敌人同样已全部解决。
	in = short()
	in.Kills, in.Leaked = maxKills-1, 1
	settleErr(t, gl, in, ErrTooShort)
}

// enemiesResolved 的边界：负值不算解决，泄漏极大值不因溢出而放行。
func TestEnemiesResolvedBounds(t *testing.T) {
	gl := GenerateLevel(1)
	maxKills := MaxKillsFor(gl)
	cases := []struct {
		name          string
		kills, leaked int
		want          bool
	}{
		{"全杀", maxKills, 0, true},
		{"少杀一只 + 漏一只", maxKills - 1, 1, true},
		{"差一只", maxKills - 1, 0, false},
		{"负击杀", -1, maxKills + 1, false},
		{"负漏怪", maxKills, -1, false},
		{"击杀超上限", maxKills + 1, 0, false},
	}
	for _, c := range cases {
		if got := enemiesResolved(gl, c.kills, c.leaked); got != c.want {
			t.Errorf("%s：enemiesResolved(%d, %d) = %v，期望 %v", c.name, c.kills, c.leaked, got, c.want)
		}
	}
}
