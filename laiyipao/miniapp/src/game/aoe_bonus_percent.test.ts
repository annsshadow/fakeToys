// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * #795：扩张装药（aoeBonus）按百分比放大技能原有溅射半径，双端一致。
 * 卡面「所有技能溅射范围 +15%」= 15（百分比），不是固定 +15 像素；
 * 基础半径 0 的单体技能不得因此获得溅射。
 */
import { describe, expect, it } from 'vitest'
import { BattleEngine, type BattleConfig } from './engine'
import type { EquippedSkill } from './heatmap'
import { defaultAttacker } from './damage'
import type { Element } from './elements'

function skill(id: number, slot: number, aoeRadius: number): EquippedSkill {
  return {
    skillId: id,
    name: '技能' + id,
    element: 'kinetic' as Element,
    kind: 'active',
    heatCost: 10n,
    cooldownMs: 1000,
    pierce: 0,
    aoeRadius,
    baseDamage: 100n,
    applyElement: '',
    applyStacks: 0n,
    projectileSpeed: 60000,
    chain: 0,
    slot,
    cooldownRemaining: 0,
  } as EquippedSkill
}
function makeEngine(aoeBonus: number): BattleEngine {
  const equipped = [skill(1, 0, 60), skill(2, 1, 200), skill(3, 2, 0), skill(4, 3, 130)]
  const cfg: BattleConfig = {
    level: { id: 1, base_hp: 100, armor_permille: 0, waves: [] } as unknown as BattleConfig['level'],
    enemies: new Map(),
    skills: new Map(),
    equipped,
    attacker: defaultAttacker(),
    seed: 1,
  }
  const engine = new BattleEngine(cfg)
  engine.buffs.aoeBonus = aoeBonus
  for (const s of equipped) {
    ;(engine as any).fire(s, { x: 100000n, y: 100000n })
  }
  return engine
}

describe('#795 aoeBonus 百分比语义与服务端一致', () => {
  it('+15%：60→69、200→230、130→149，基础 0 单体技能保持 0', () => {
    const radii = makeEngine(15).projectiles.map((p) => p.aoeRadius)
    expect(radii).toEqual([69, 230, 0, 149])
  })

  it('无加成时半径保持原值；+30% 同样按百分比放大且不使单体技能获得溅射', () => {
    expect(makeEngine(0).projectiles.map((p) => p.aoeRadius)).toEqual([60, 200, 0, 130])
    expect(makeEngine(30).projectiles.map((p) => p.aoeRadius)).toEqual([78, 260, 0, 169])
  })
})
