// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import "testing"

// #795：“扩张装药”卡面为「所有技能溅射范围 +15%」。
// AoeBonus 是百分比（15 = 15%），不是像素/距离单位；且只有原本有溅射的技能才应放大。
func TestT4AoeBonusIsPercentOfBaseRadius(t *testing.T) {
	e := newProbeEngine()
	e.Buffs.AoeBonus = 15
	target := &Enemy{UID: 1, X: ToFixed(100), Y: ToFixed(100)}
	for _, c := range []struct{ base, want int64 }{
		{60, 69},
		{200, 230},
		{0, 0}, // 单体技能不得凭空获得溅射
	} {
		e.Projectiles = nil
		e.fire(&EquippedSkill{SkillID: 1, ProjectileSpeed: 60000, AoeRadius: c.base}, target)
		if len(e.Projectiles) != 1 {
			t.Fatalf("base=%d 未发射弹丸", c.base)
		}
		if got := e.Projectiles[0].AoeRadius; got != c.want {
			t.Errorf("base=%d AoeBonus=15 → AoeRadius=%d，期望 %d（+15%%，非 +15）", c.base, got, c.want)
		}
	}
}
