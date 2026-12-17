// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import "testing"

// TestArmorShredClampsEffectiveArmor 守住「削甲到 0 为止，不为负」。
//
// # 旧实现的缺陷
//
// 三处护甲折算都写成
//
//	if en.ArmorShredMs > 0 && en.ArmorPermille > en.ArmorShredPermille {
//		effArmor = en.ArmorPermille - en.ArmorShredPermille
//	}
//
// 于是当削甲量（armor_break 的 150‰）**不小于**目标护甲时，护甲被原样保留：
//
//	50 护甲 + 150 削甲 → 仍是 50（削甲完全失效）
//	200 护甲 + 150 削甲 → 50
//
// 削甲反而只对高护甲有效，与紧邻的注释「削到 0 为止，不为负」相反，
// 也与客户端 `miniapp/src/game/engine.ts` 三处
// `armorPermille > armorShredPermille ? 差 : 0n` 不一致。
// 两端不一致的后果不是数值偏差，而是**整局重算哈希不符**：
// 服务端重算与客户端重放对同一局给出不同伤害 → 合法战报被判不可信。
//
// # 判据为什么是「与等价无削甲护甲的受伤相同」
//
// 直接断言 `effArmor` 需要一个新函数（旧码里没有），那证明不了旧码错。
// 这里走**真实路径**（燃烧云 updateBurnClouds 是三处调用点之一），
// 用受伤量作为可观测量：削甲后的敌人必须与被削到的那一档护甲受同样的伤。
func TestArmorShredClampsEffectiveArmor(t *testing.T) {
	const hp = int64(1_000_000)
	cases := []struct {
		name      string
		armor     int64
		shredMs   int64
		shred     int64
		wantArmor int64 // 无削甲时等价的护甲
	}{
		{"削甲量大于护甲：夹到 0", 50, 1000, 150, 0},
		{"削甲量正好等于护甲：夹到 0", 150, 1000, 150, 0},
		{"削甲量小于护甲：取差值", 200, 1000, 150, 50},
		{"削甲期已过：原护甲", 50, 0, 150, 50},
		{"零护甲：仍为 0", 0, 1000, 150, 0},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			e := newProbeEngine()
			e.Phase = PhaseWave
			e.Enemies = []*Enemy{
				{UID: 1, X: 500000, Y: 500000, HP: hp, MaxHP: hp, SpawnProgress: SpawnProgressFull,
					ArmorPermille: c.armor, ArmorShredMs: c.shredMs, ArmorShredPermille: c.shred},
				{UID: 2, X: 500000, Y: 500000, HP: hp, MaxHP: hp, SpawnProgress: SpawnProgressFull,
					ArmorPermille: c.wantArmor},
			}
			e.triggerBurnCloud(&Enemy{X: 500000, Y: 500000}, 10000, 100)
			e.updateBurnClouds()

			got, want := hp-e.Enemies[0].HP, hp-e.Enemies[1].HP
			if got != want {
				t.Fatalf("护甲 %d + 削甲 %d（生效 %v）受伤 %d，等价护甲 %d 受伤 %d —— "+
					"有效护甲没有夹到 [0, 护甲]",
					c.armor, c.shred, c.shredMs > 0, got, c.wantArmor, want)
			}
		})
	}
}
