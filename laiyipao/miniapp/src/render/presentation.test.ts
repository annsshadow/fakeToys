// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 战斗表现编排层测试。
 *
 * 核心判据（可证伪）：
 *  1. 一次命中 → 恰好一次 damageNumber + 一次 hitSound + 一次 hitstop；
 *  2. 暴击改变样式（crit=true）与顿帧时长；
 *  3. reducedMotion 关掉顿帧/边缘闪，但保留伤害数字与音效；
 *  4. 对象池跨 tick 复用同一批对象引用（稳定帧零新分配）；
 *  5. 抗性反应闪屏强度低于普通反应。
 *
 * 测试只看 cue 序列，不碰 canvas/DOM —— 表现规则与绘制彻底解耦。
 */
import { describe, it, expect } from 'vitest'
import { PresentationPlanner, reactionTier, type PresentationCue } from './presentation'
import type { BattleEvent } from '@/game/engine'

function kinds(cues: readonly PresentationCue[]): string[] {
  return cues.map((c) => c.kind)
}

function hit(crit = false): BattleEvent {
  return { type: 'hit', x: 0n, y: 0n, damage: 123n, crit }
}

describe('render/presentation', () => {
  it('一次命中 → damageNumber + sound + hitstop + impactBurst（首击无连击）', () => {
    const planner = new PresentationPlanner()
    const cues = planner.ingest([hit()])
    expect(kinds(cues)).toEqual(['damageNumber', 'sound', 'hitstop', 'impactBurst'])
    expect(cues[0].value).toBe(123)
    expect(cues[0].crit).toBe(false)
    expect(cues[1].sound).toBe('hit')
    expect(cues[2].value).toBeGreaterThan(0)
    expect(cues[3].kind).toBe('impactBurst')
    expect(cues[3].value).toBe(123)
  })

  it('暴击改变伤害数字样式并延长顿帧', () => {
    const planner = new PresentationPlanner()
    const normal = planner.ingest([hit(false)])
    const normalStop = normal[2].value
    const crit = planner.ingest([hit(true)])
    expect(crit[0].crit).toBe(true)
    expect(crit[2].value).toBeGreaterThan(normalStop)
  })

  it('reducedMotion 关掉顿帧/边缘闪/爆点/连击，但保留伤害数字与音效', () => {
    const planner = new PresentationPlanner(128, { reducedMotion: true })
    const cues = planner.ingest([hit(), hit(), { type: 'reaction', reaction: 'steam_burst', x: 0n, y: 0n, damage: 50n, resisted: false } as BattleEvent])
    expect(kinds(cues)).not.toContain('hitstop')
    expect(kinds(cues)).not.toContain('reactionFlash')
    expect(kinds(cues)).not.toContain('impactBurst')
    expect(kinds(cues)).not.toContain('combo')
    expect(kinds(cues)).toContain('damageNumber')
    expect(cues.some((c) => c.kind === 'sound' && c.sound === 'hit')).toBe(true)
  })

  it('可在运行中切换 reducedMotion', () => {
    const planner = new PresentationPlanner()
    expect(kinds(planner.ingest([hit()]))).toContain('hitstop')
    planner.setReducedMotion(true)
    expect(planner.isReducedMotion()).toBe(true)
    expect(kinds(planner.ingest([hit()]))).not.toContain('hitstop')
  })

  it('抗性反应的闪屏强度低于普通反应', () => {
    const planner = new PresentationPlanner()
    const base = { type: 'reaction' as const, reaction: 'steam_burst' as const, x: 0n, y: 0n, damage: 50n }
    const normal = planner.ingest([{ ...base, resisted: false } as BattleEvent])
    // 立刻取数值快照：cue 对象跨 tick 复用，不能持有引用与下一次比较
    const normalFlash = normal.find((c) => c.kind === 'reactionFlash')!.value
    const normalAdvantage = normal.find((c) => c.kind === 'reactionFlash')!.advantage
    const resisted = planner.ingest([{ ...base, resisted: true } as BattleEvent])
    const resistedFlash = resisted.find((c) => c.kind === 'reactionFlash')!.value
    const resistedAdvantage = resisted.find((c) => c.kind === 'reactionFlash')!.advantage
    expect(normalFlash).toBeGreaterThan(resistedFlash)
    expect(normalAdvantage).toBe(true)
    expect(resistedAdvantage).toBe(false)
  })

  it('反应三档：普通(tier2) > 抗性(tier1) > 免疫(tier0)，强度递减', () => {
    const planner = new PresentationPlanner()
    const base = { type: 'reaction' as const, reaction: 'steam_burst' as const, x: 0n, y: 0n }
    const mk = (damage: bigint, resisted: boolean) =>
      planner.ingest([{ ...base, damage, resisted } as BattleEvent]).find((c) => c.kind === 'reactionFlash')!
    const normal = mk(50n, false)
    const n = { value: normal.value, tier: normal.tier }
    const resisted = mk(50n, true)
    const r = { value: resisted.value, tier: resisted.tier }
    const immune = mk(0n, true)
    const im = { value: immune.value, tier: immune.tier }
    expect(n.tier).toBe(2)
    expect(r.tier).toBe(1)
    expect(im.tier).toBe(0)
    expect(n.value).toBeGreaterThan(r.value)
    expect(r.value).toBeGreaterThan(im.value)
    // reactionTier 是纯函数，可直接验证分档判据
    type ReactionEvt = Extract<BattleEvent, { type: 'reaction' }>
    expect(reactionTier({ ...base, damage: 50n, resisted: false } as ReactionEvt)).toBe(2)
    expect(reactionTier({ ...base, damage: 50n, resisted: true } as ReactionEvt)).toBe(1)
    expect(reactionTier({ ...base, damage: 0n, resisted: true } as ReactionEvt)).toBe(0)
    expect(reactionTier({ ...base, damage: 0n, resisted: false } as ReactionEvt)).toBe(2)
  })

  it('kill / wave_start / 胜负映射到对应 cue', () => {
    const planner = new PresentationPlanner()
    expect(kinds(planner.ingest([{ type: 'kill', x: 0n, y: 0n, boss: true } as BattleEvent]))).toEqual(['deathFade'])
    expect(planner.ingest([{ type: 'kill', x: 0n, y: 0n, boss: true } as BattleEvent])[0].value).toBe(1)
    expect(kinds(planner.ingest([{ type: 'wave_start', index: 3 } as BattleEvent]))).toEqual(['summonFade'])
    expect(kinds(planner.ingest([{ type: 'won', score: 10, stars: 3 } as BattleEvent]))).toEqual(['sound'])
    expect(planner.ingest([{ type: 'won', score: 10, stars: 3 } as BattleEvent])[0].sound).toBe('win')
    expect(planner.ingest([{ type: 'lost', score: 1 } as BattleEvent])[0].sound).toBe('lose')
  })

  it('连击：连续命中累加，>=2 才产 combo cue，中断事件清零', () => {
    const planner = new PresentationPlanner()
    planner.ingest([hit()])
    expect(planner.combo).toBe(1)
    expect(kinds(planner.ingest([hit()]))).toContain('combo')
    const c2 = planner.ingest([hit()]).find((c) => c.kind === 'combo')!
    expect(c2.value).toBe(3)
    // leak 打断连击
    planner.ingest([{ type: 'leak', damage: 1n } as BattleEvent])
    expect(planner.combo).toBe(0)
    expect(kinds(planner.ingest([hit()]))).not.toContain('combo')
    // kill 也打断
    planner.ingest([hit()]) // combo=2
    planner.ingest([{ type: 'kill', x: 0n, y: 0n, boss: false } as BattleEvent])
    expect(planner.combo).toBe(0)
  })

  it('无表现的事件与空批次产出空 cue', () => {
    const planner = new PresentationPlanner()
    expect(planner.ingest([])).toHaveLength(0)
    expect(planner.ingest([
      { type: 'overheat' } as BattleEvent,
      { type: 'terrain', kind: 'oil_drum', x: 0, y: 0 } as BattleEvent,
    ])).toHaveLength(0)
  })

  it('对象池跨 tick 复用同一批引用（稳定帧零新分配）', () => {
    const planner = new PresentationPlanner()
    // 每次 hit 前用 leak 清零连击，保证两帧 cue 结构完全一致（都是首击 4 个 cue，无 combo），
    // 这样「引用复用」的断言才只测对象池、不被 combo 累积的数量变化干扰。
    planner.ingest([{ type: 'leak', damage: 1n } as BattleEvent])
    const first = planner.ingest([hit()])
    const firstRefs = [...first]
    planner.ingest([{ type: 'leak', damage: 1n } as BattleEvent])
    const second = planner.ingest([hit()])
    expect(second.length).toBe(firstRefs.length)
    for (let i = 0; i < firstRefs.length; i++) {
      expect(second[i]).toBe(firstRefs[i])
    }
    expect(second).toBe(first) // 结果数组本身也复用
  })

  it('池容量溢出时丢弃并计数，绝不临时分配', () => {
    const planner = new PresentationPlanner(3)
    // 两次命中需要 8 个 cue（damageNumber/sound/hitstop/impactBurst ×2），池只有 3 个槽
    const cues = planner.ingest([hit(), hit()])
    expect(cues).toHaveLength(3)
    expect(planner.getOverflow()).toBeGreaterThan(0)
    expect(planner.dropped).toBe(planner.getOverflow())
  })

  it('性能护栏：容量内重复 ingest 不新增分配（对象引用与数组恒复用）', () => {
    const planner = new PresentationPlanner(128)
    // 两发命中（含 combo）远小于 128 容量 → 零丢弃
    const first = planner.ingest([hit(), hit()])
    const refs = [...first]
    expect(planner.dropped).toBe(0)
    for (let i = 0; i < 100; i++) {
      const next = planner.ingest([hit(), hit()])
      expect(next).toBe(first)
      expect(planner.dropped).toBe(0)
    }
    for (let i = 0; i < refs.length; i++) expect(first[i]).toBe(refs[i])
  })
})
