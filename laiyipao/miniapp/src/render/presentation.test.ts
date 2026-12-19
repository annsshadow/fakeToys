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
import { PresentationPlanner, type PresentationCue } from './presentation'
import type { BattleEvent } from '@/game/engine'

function kinds(cues: readonly PresentationCue[]): string[] {
  return cues.map((c) => c.kind)
}

function hit(crit = false): BattleEvent {
  return { type: 'hit', x: 0n, y: 0n, damage: 123n, crit }
}

describe('render/presentation', () => {
  it('一次命中 → 恰好一次 damageNumber + 一次 hitSound + 一次 hitstop', () => {
    const planner = new PresentationPlanner()
    const cues = planner.ingest([hit()])
    expect(kinds(cues)).toEqual(['damageNumber', 'sound', 'hitstop'])
    expect(cues[0].value).toBe(123)
    expect(cues[0].crit).toBe(false)
    expect(cues[1].sound).toBe('hit')
    expect(cues[2].value).toBeGreaterThan(0)
  })

  it('暴击改变伤害数字样式并延长顿帧', () => {
    const planner = new PresentationPlanner()
    const normal = planner.ingest([hit(false)])
    const normalStop = normal[2].value
    const crit = planner.ingest([hit(true)])
    expect(crit[0].crit).toBe(true)
    expect(crit[2].value).toBeGreaterThan(normalStop)
  })

  it('reducedMotion 关掉顿帧与边缘闪，但保留伤害数字与音效', () => {
    const planner = new PresentationPlanner(128, { reducedMotion: true })
    const cues = planner.ingest([hit(), { type: 'reaction', reaction: 'steam_burst', x: 0n, y: 0n, damage: 50n, resisted: false } as BattleEvent])
    expect(kinds(cues)).not.toContain('hitstop')
    expect(kinds(cues)).not.toContain('reactionFlash')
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

  it('kill / wave_start / 胜负映射到对应 cue', () => {
    const planner = new PresentationPlanner()
    expect(kinds(planner.ingest([{ type: 'kill', x: 0n, y: 0n, boss: true } as BattleEvent]))).toEqual(['deathFade'])
    expect(planner.ingest([{ type: 'kill', x: 0n, y: 0n, boss: true } as BattleEvent])[0].value).toBe(1)
    expect(kinds(planner.ingest([{ type: 'wave_start', index: 3 } as BattleEvent]))).toEqual(['summonFade'])
    expect(kinds(planner.ingest([{ type: 'won', score: 10, stars: 3 } as BattleEvent]))).toEqual(['sound'])
    expect(planner.ingest([{ type: 'won', score: 10, stars: 3 } as BattleEvent])[0].sound).toBe('win')
    expect(planner.ingest([{ type: 'lost', score: 1 } as BattleEvent])[0].sound).toBe('lose')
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
    const first = planner.ingest([hit()])
    const firstRefs = [...first]
    const second = planner.ingest([hit()])
    expect(second.length).toBe(firstRefs.length)
    for (let i = 0; i < firstRefs.length; i++) {
      expect(second[i]).toBe(firstRefs[i])
    }
    expect(second).toBe(first) // 结果数组本身也复用
  })

  it('池容量溢出时丢弃并计数，绝不临时分配', () => {
    const planner = new PresentationPlanner(3)
    // 两次命中需要 6 个 cue，池只有 3 个槽 → 后 3 个被丢弃并计数
    const cues = planner.ingest([hit(), hit()])
    expect(cues).toHaveLength(3)
    expect(planner.getOverflow()).toBe(3)
  })
})
