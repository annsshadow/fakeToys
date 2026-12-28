// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, it, expect } from 'vitest'
import fixture from '@vectors/smoke_levels.json'
import {
  BattleEngine,
  BURN_CLOUD_DPS_PERMILLE,
  BURN_CLOUD_MS,
  SPAWN_PROGRESS_FULL,
  TICK_MS,
  type BattleConfig,
} from './engine'
import { Terrain, toFixed } from './terrain'
import { defaultAttacker } from './damage'
import type { EquippedSkill } from './heatmap'
import type { Enemy, EnemyDef, GeneratedLevel, Projectile, SkillDef } from './types'
import type { Element } from './elements'

/**
 * burn_cloud 持续火区（2026-12-15，D2「最佳判断最小实现」）。
 *
 * # 产品假设（PRD Outstanding Question「火区做不做/存在哪」）
 *
 * 1. 反应 `corrosion -> fire` 触发 burn_cloud 后，以**触发时命中敌人的位置**
 *    为圆心生成一个固定火区；半径 = `REACTIONS.burn_cloud.aoeRadius`（100px）；
 * 2. 火区每秒造成「生成那次 reactionDamage 的 50%」，`BURN_CLOUD_MS=4000`
 *    后消失；按 50ms tick 均摊；
 * 3. 每 tick 伤害走 applyReactionSplash（护甲/护盾口径同溅射），**不施层、
 *    不触发新反应、不消耗 rng**；火区实体不进 replay_skills 段。
 *
 * 契约文件 reaction_specs.json 只能锁 aoe_radius 数值，锁不住「消费方式」：
 * 若把 burn_cloud 的 aoeRadius 接回 triggerReactionAoe（即时溅射）或只做屏幕
 * 震动，数值仍对、机制语义却全错。这里用行为用例钉住持续伤害语义。
 */

const level = (fixture.levels as unknown as GeneratedLevel[]).find((l) => l.id === 1)!
const enemyMap = new Map<number, EnemyDef>(
  (fixture.enemies as unknown as EnemyDef[]).map((e) => [e.id, e]),
)
const skillMap = new Map<number, SkillDef>(
  [
    ...(fixture.skills as unknown as SkillDef[]),
    ...(fixture.composite_skills as unknown as SkillDef[]),
  ].map((s) => [s.id, s]),
)

interface EngineInternals {
  enemies: Enemy[]
  projectiles: Projectile[]
  skills: EquippedSkill[]
  reactionsCount: number
  triggerBurnCloud(enemy: Enemy, reactionDamage: bigint): void
  spawnEnemy(enemyId: number, uid: number): void
  updateProjectiles(): void
  updateBurnClouds(): void
}

/** 构造一颗火焰弹丸的引擎：腐蚀层预置在敌人身上，火命中触发 burn_cloud。 */
function mkEngine(): BattleEngine {
  const fireSkill = [...skillMap.values()]
    .filter((s) => s.kind === 'active' && s.element === 'fire')
    .sort((a, b) => a.id - b.id)[0]!
  const equipped: EquippedSkill[] = [
    {
      skillId: fireSkill.id,
      name: fireSkill.name,
      element: fireSkill.element as Element,
      kind: fireSkill.kind,
      heatCost: BigInt(fireSkill.heat_cost),
      cooldownMs: fireSkill.cooldown_ms,
      pierce: 0,
      aoeRadius: 0,
      baseDamage: BigInt(fireSkill.base_damage),
      applyElement: (fireSkill.apply_element ?? '') as Element | '',
      applyStacks: BigInt(fireSkill.apply_stacks),
      projectileSpeed: 1_000_000,
      chain: 0,
      slot: 0,
      cooldownRemaining: 0,
    },
  ]
  const cfg: BattleConfig = {
    level,
    enemies: enemyMap,
    skills: skillMap,
    equipped,
    attacker: defaultAttacker(),
    seed: 1,
  }
  return new BattleEngine(cfg)
}

function placeEnemy(eng: BattleEngine, x: number, y: number, uid: number): Enemy {
  const def = [...enemyMap.values()][0]!
  const inner = eng as unknown as EngineInternals
  inner.spawnEnemy(def.id, uid)
  const e = inner.enemies[inner.enemies.length - 1]!
  e.x = BigInt(x * 1000)
  e.y = BigInt(y * 1000)
  e.hp = 10_000_000n
  e.maxHp = 10_000_000n
  e.shield = 0n
  e.spawnProgress = SPAWN_PROGRESS_FULL
  return e
}

function fireAt(eng: BattleEngine, x: number, y: number, damage = 5_000n): void {
  const inner = eng as unknown as EngineInternals
  const s = inner.skills[0]!
  inner.projectiles.push({
    uid: 9000 + inner.projectiles.length,
    skillId: s.skillId,
    element: s.element,
    x: toFixed(x),
    y: toFixed(y),
    vx: toFixed(20) * BigInt(TICK_MS),
    vy: 0n,
    damage,
    applyStacks: s.applyStacks,
    aoeRadius: s.aoeRadius,
    chainLeft: s.chain,
    pierceLeft: s.pierce,
    hitSet: new Set<number>(),
    hitCounted: false,
    dead: false,
    trailLen: 3,
    slot: 0,
  })
}

function fly(eng: BattleEngine, ticks = 12): void {
  const inner = eng as unknown as EngineInternals
  for (let i = 0; i < ticks; i++) {
    if (inner.projectiles.length === 0) return
    inner.updateProjectiles()
  }
}

describe('burn_cloud 持续火区（2026-12-15）', () => {
  it('corrosion→fire 触发后在命中位置生成固定半径火区', () => {
    const eng = mkEngine()
    const a = placeEnemy(eng, 100, 500, 1)
    a.stacks.set('corrosion', 3n)
    fireAt(eng, 0, 500)
    fly(eng)

    expect(eng.burnClouds).toHaveLength(1)
    expect(eng.burnClouds[0]!.x).toBe(a.x)
    expect(eng.burnClouds[0]!.y).toBe(a.y)
    expect(eng.burnClouds[0]!.radius).toBe(toFixed(100))
    expect(eng.burnClouds[0]!.remainingMs).toBe(BURN_CLOUD_MS)
    expect(eng.burnClouds[0]!.dps).toBeGreaterThan(0n)
  })

  it('半径内敌人逐 tick 掉血，半径外不受影响（且是一次性触发）', () => {
    const eng = mkEngine()
    const a = placeEnemy(eng, 100, 500, 1)
    const inside = placeEnemy(eng, 200, 500, 2) // 距 a 100px < 100? 用 50px
    inside.x = toFixed(150)
    const outside = placeEnemy(eng, 500, 500, 3)
    a.stacks.set('corrosion', 3n)
    fireAt(eng, 0, 500)
    fly(eng)

    const insideHp = inside.hp
    const outsideHp = outside.hp
    const inner = eng as unknown as EngineInternals
    inner.updateBurnClouds()
    inner.updateBurnClouds()

    expect(inside.hp).toBeLessThan(insideHp)
    expect(outside.hp).toBe(outsideHp)
    expect(eng.burnClouds).toHaveLength(1) // 一次触发，只生成一个火区
    expect((eng as unknown as EngineInternals).reactionsCount).toBe(1) // 火区不触发新反应
  })

  it('4 秒后火区自动消失（4000/50=80 tick 后清理）', () => {
    const eng = mkEngine()
    const a = placeEnemy(eng, 100, 500, 1)
    a.stacks.set('corrosion', 3n)
    fireAt(eng, 0, 500)
    fly(eng)
    expect(eng.burnClouds).toHaveLength(1)

    const inner = eng as unknown as EngineInternals
    for (let i = 0; i < BURN_CLOUD_MS / TICK_MS; i++) inner.updateBurnClouds()
    expect(eng.burnClouds).toHaveLength(0)
  })

  it('火区伤害按 50%/秒均摊到每 tick（dps 口径）', () => {
    const eng = mkEngine()
    const target = placeEnemy(eng, 100, 500, 1)
    target.armorPermille = 0n
    const inner = eng as unknown as EngineInternals
    inner.triggerBurnCloud(target, 10000n)
    expect(BURN_CLOUD_DPS_PERMILLE).toBe(500)
    expect(eng.burnClouds[0]!.dps).toBe(5000n)
    const initial = target.hp
    inner.updateBurnClouds()
    expect(initial - target.hp).toBe(250n)
    for (let tick = 1; tick < BURN_CLOUD_MS / TICK_MS; tick++) inner.updateBurnClouds()
    expect(initial - target.hp).toBe(20000n)
  })

  it('火区击杀与直接击杀一样触发蓄能塔，不会重复充能', () => {
    const engine = mkEngine()
    const inner = engine as unknown as EngineInternals
    const target = placeEnemy(engine, 100, 500, 1)
    const other = placeEnemy(engine, 600, 500, 2)
    engine.terrains = [new Terrain({ kind: 'charge_tower', x: 20, y: 20, param: 1 })]
    target.hp = 1n
    target.stacks.set('ice', 2n)
    inner.triggerBurnCloud(target, 10000n)
    inner.updateBurnClouds()
    inner.updateBurnClouds()
    expect(target.dead).toBe(true)
    expect(other.stacks.get('ice')).toBe(1n)
    expect(engine.terrainUsed).toEqual(['charge_tower'])
  })
})
