// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

// 结算守恒（t126 / H-1）。
//
// 每条用例对应一种「上界各自合法、组合起来不可能」的伪造：
// 单独看 kills、leaked、shots 都在范围内，但它们不可能同时发生在一局真实战斗里。
// 没有这些守恒，一个合法 token 就能靠伪造数字拿满掉落、星级与胜利进度。

import "testing"

// 一只怪只能被结算一次：击杀或漏怪。
//
// 利用方式：kills=maxKills（拿满击杀掉落）、leaked=maxKills
// （让 enemiesResolved 成立），两个上界检查都通过。
func TestValidateSettleRejectsKillsPlusLeakedOverTotal(t *testing.T) {
	gl := testLevel()
	in := baseInput(gl)
	in.Kills = MaxKillsFor(gl)
	in.Leaked = MaxKillsFor(gl)
	settleErr(t, gl, in, ErrTooManyLeaked)
}

// 有击杀却一次都没发射过 = 伪造。
//
// 利用方式：shots=0 时 reactions 的上界（shots*8）恒为 0，
// 但 kills 仍然可以报满，掉落照拿。
func TestValidateSettleRejectsKillsWithoutShots(t *testing.T) {
	gl := testLevel()
	in := baseInput(gl)
	in.Kills = 1
	in.Shots = 0
	in.Hits = 0
	in.Reactions = 0
	settleErr(t, gl, in, ErrInvalidHitRate)
}

// 胜利时防线必须还活着：引擎在 BaseHP 归零的那一刻只会判负。
//
// 利用方式：hp_left=0 + result=win + kills=maxKills 仍被当成胜利，
// 拿到胜利能量、通关进度与 max_stage 解锁。
func TestValidateSettleRejectsWinWithZeroHP(t *testing.T) {
	gl := testLevel()
	in := winInput(gl)
	in.HPLeft = 0
	settleErr(t, gl, in, ErrInvalidField)
}

// 胜利不可能「全部漏怪」：守恒下 leaked=maxKills 等价于零击杀。
//
// 利用方式：kills=0 + leaked=maxKills + hp_left 拉高，enemiesResolved
// 无条件成立，一枪未开也能拿胜利奖励。
func TestValidateSettleRejectsWinWithAllEnemiesLeaked(t *testing.T) {
	gl := testLevel()
	in := winInput(gl)
	in.Kills = 0
	in.Leaked = MaxKillsFor(gl)
	in.Shots = 0
	in.Hits = 0
	in.Reactions = 0
	in.HPLeft = int(gl.BaseHP)
	settleErr(t, gl, in, ErrTooManyLeaked)
}
