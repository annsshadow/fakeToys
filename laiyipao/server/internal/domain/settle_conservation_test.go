// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

// 结算守恒（t126 / H-1）。
//
// 每条用例对应一种「上界各自合法、组合起来不可能」的伪造：
// 单独看 kills、leaked、shots 都在范围内，但它们不可能同时发生在一局真实战斗里。
// 没有这些守恒，一个合法 token 就能靠伪造数字拿满掉落、星级与胜利进度。

import "testing"

// 引擎的 Leaked 记录漏怪**事件**数（远程敌人在射程内每次攻击都会 +1），
// 合法战斗中 kills+Leaked 可以超过总怪数；唯一敌人归属由重放真值精确比对保证，
// ValidateSettle 不能把这种战斗误判为超额上报。
func TestValidateSettleAllowsRepeatedLeakEventsWithMaxKills(t *testing.T) {
	gl := testLevel()
	in := baseInput(gl)
	in.Kills = MaxKillsFor(gl)
	in.Leaked = MaxKillsFor(gl)
	in.HPLeft = 0
	in.Shots = legalShots(gl, in.DurationMs)
	settleOK(t, gl, in)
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
// 利用方式：kills=0 + leaked=maxKills，enemiesResolved 无条件成立，
// 一枪未开也能拿胜利奖励。
//
// t166 之后「hp_left 拉满」那种伪造会先在 hp↔漏怪的交叉校验被拒
// （见 settle_hpleft_leak_test.go），所以这里给一个与漏怪数一致、
// 但仍为正的血量，确保打到的是「胜利不得全部漏怪」这条规则本身。
func TestValidateSettleRejectsWinWithAllEnemiesLeaked(t *testing.T) {
	gl := testLevel()
	in := winInput(gl)
	in.Kills = 0
	in.Leaked = MaxKillsFor(gl)
	in.Shots = 0
	in.Hits = 0
	in.Reactions = 0
	in.HPLeft = 1
	settleErr(t, gl, in, ErrTooManyLeaked)
}
