// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import (
	"testing"
	"time"
)

// TestE5_HPLeftConsistentWithLeaked 钉住 hp_left 与漏怪伤害的交叉校验（t166 / t161 ⑤）。
//
// 漏怪伤害不是常数：远程怪按攻击力缩放、杂兵按底血的 1/LeakDamageDivisor，
// 两者再过防线护甲（engine_enemy.go:164-173、damage.go:475-494）。
// 结算请求里没有构筑，所以服务端只能校验**上界**（每只至少扣多少）；
// 等式的精确校验在重放比对里（recompute_engine.go 对 hp_left 精确比较）。
//
// 反证：删掉 battle.go 第 2c 步的交叉校验 →「满载血量却报告漏怪」变红。
func TestE5_HPLeftConsistentWithLeaked(t *testing.T) {
	gl := meleeOnlyLevel()
	perLeak := gl.BaseHP / LeakDamageDivisor

	t.Run("满载血量却报告漏怪必须被拒", func(t *testing.T) {
		in := baseInput(gl)
		in.Leaked = 3
		in.HPLeft = int(gl.BaseHP)
		if _, err := validateOne(gl, in); err == nil {
			t.Fatalf("漏怪 3 只却报满血 %d，应被拒绝", in.HPLeft)
		}
	})

	t.Run("无护甲时恰好按每只 1/10 底血扣", func(t *testing.T) {
		in := baseInput(gl)
		in.Leaked = 3
		in.HPLeft = int(gl.BaseHP - 3*perLeak)
		settleOK(t, gl, in)
	})

	t.Run("护甲拉满的合法上报不得误杀", func(t *testing.T) {
		min := applyArmor(perLeak, MaxArmorPermille)
		if min >= perLeak {
			t.Fatalf("护甲没有降低漏怪伤害：min=%d per=%d", min, perLeak)
		}
		in := baseInput(gl)
		in.Leaked = 3
		in.HPLeft = int(gl.BaseHP - 3*min) // 恰好落在这条上界上
		settleOK(t, gl, in)
	})

	t.Run("复活局从抬高后的初始血量起算", func(t *testing.T) {
		now := time.Now()
		tok := usableToken(gl.ID, now)
		tok.Revived = true
		extra := ReviveExtraBaseHP(gl)
		in := baseInput(gl)
		in.Leaked = 3
		// 合法：初始血量 = BaseHP + extra，漏怪伤害仍以 baseHpMax(=BaseHP) 计
		in.HPLeft = int(gl.BaseHP + extra - 3*perLeak)
		if _, err := ValidateSettle(tok, gl, in, antiCheatLimits(), now); err != nil {
			t.Fatalf("复活局合法上报被拒：%v", err)
		}
		// 非法：满血（含复活加成）却报告漏怪
		in.HPLeft = int(gl.BaseHP + extra)
		if _, err := ValidateSettle(tok, gl, in, antiCheatLimits(), now); err == nil {
			t.Fatal("复活局漏怪 3 只却报满血，应被拒绝")
		}
	})

	t.Run("没漏怪时不受影响", func(t *testing.T) {
		in := baseInput(gl)
		in.Leaked = 0
		in.HPLeft = int(gl.BaseHP)
		settleOK(t, gl, in)
	})
}

// meleeOnlyLevel 返回一个全部由无攻击力杂兵组成的关卡副本。
//
// 这类敌人的漏怪伤害只剩 breachDamage，期望值可以写死；
// 护甲仍是未知量，所以断言只涉及上界。
func meleeOnlyLevel() GeneratedLevel {
	gl := GenerateLevel(1)
	gl.Waves = []Wave{{Index: 0, Spawns: []Spawn{{EnemyID: 1, Count: 20}}}}
	return gl
}

// TestLeakDamageMirrorMatchesEngineConstants 钉住结算侧副本与引擎公式。
//
// 两处公式漂移时，交叉校验只会变松或变紧、不会报错，
// 所以用引擎自己的常量做数值锚点。
func TestLeakDamageMirrorMatchesEngineConstants(t *testing.T) {
	const base = 1000
	if got := leakDamageNoArmor(base, 0); got != base/LeakDamageDivisor {
		t.Errorf("杂兵漏怪伤害 = %d，期望 %d", got, base/LeakDamageDivisor)
	}
	if got := leakDamageNoArmor(base, LeakAttackerDivisor); got != base {
		t.Errorf("攻击力 %d 的漏怪伤害 = %d，期望 %d", LeakAttackerDivisor, got, base)
	}
	if got := leakDamageNoArmor(base, -5); got != base/LeakDamageDivisor {
		t.Errorf("负攻击力应按杂兵算：%d", got)
	}
}
