// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 战斗表现编排层（presentation orchestration，2026-12-19）。
 *
 * # 为什么单独成层
 *
 * 渲染层（render/canvas.ts）此前把「事件 → 表现」散在 handleEvents 里，
 * 与大量精确计数断言（closePath 精确次数、arc≤16、fillRect 计数）耦合，
 * 任何新增表现都可能悄悄改掉既有 draw call 预算。
 *
 * 本层把「一份事件流 → 一组表现意图（cue）」抽成**纯逻辑**：
 *  - 只读 BattleEvent，绝不碰引擎状态、不写回、不进 replayHash；
 *  - 用对象池复用 cue，稳定帧内零新分配（性能护栏）；
 *  - `sound` cue 是**同源声明**：实际播放仍由 audio/battle-sfx 消费同一份事件完成，
 *    本层不触发第二次播放，避免漏播/重复播放两种反向缺陷。
 *
 * 视觉层只做薄接入：读取 damageNumber / hitstop / reactionFlash / deathFade /
 * summonFade 这些 cue 增强已有画面，不改战斗规则、不改数值、不改逻辑时钟。
 */
import type { BattleEvent } from '../game/engine'

/** 表现意图种类。 */
export type PresentationKind =
  | 'damageNumber'
  | 'sound'
  | 'hitstop'
  | 'reactionFlash'
  | 'deathFade'
  | 'summonFade'

/**
 * 扁平 cue 结构：字段语义由 kind 决定，结构统一便于对象池复用。
 * 这不是 discriminated union —— 池化需要「形状一致、只改值」。
 */
export interface PresentationCue {
  kind: PresentationKind
  /** damageNumber: 伤害数值；hitstop: 时长 ms；reactionFlash: 0..1 强度 */
  value: number
  /** damageNumber: 暴击（影响样式） */
  crit: boolean
  /** damageNumber: 克制/反应（影响样式） */
  advantage: boolean
  /** reactionFlash: 反应 key（决定边缘色） */
  element: string
  /** sound: 音效名（与 sfx.ts 的 SfxName 对齐） */
  sound: string
}

export interface PresentationOptions {
  /**
   * 低动效开关：关闭顿帧与屏幕边缘闪，保留伤害数字与音效。
   * 默认 false（与既有表现一致）；可由 setStorage('lyp_reduced_motion') 驱动。
   */
  reducedMotion?: boolean
}

/** 单次 tick 的表现槽上限：超出即丢弃并计入 overflow，绝不临时分配。 */
const DEFAULT_CAPACITY = 128

function makeCue(): PresentationCue {
  return { kind: 'damageNumber', value: 0, crit: false, advantage: false, element: '', sound: '' }
}

/**
 * 把一份事件流编排为表现 cue。
 *
 * 对象池：`ingest()` 复用同一组 cue 对象与同一个结果数组，跨 tick 返回引用相同，
 * 调用方**不得**长期持有返回值（下一次 ingest 会覆盖）。于是稳定态下
 * 每帧新增分配为 0；只有首次构造分配 capacity 个槽。
 */
export class PresentationPlanner {
  private readonly pool: PresentationCue[]
  private readonly out: PresentationCue[] = []
  private reducedMotion: boolean
  private overflow = 0

  constructor(capacity = DEFAULT_CAPACITY, options: PresentationOptions = {}) {
    this.pool = Array.from({ length: capacity }, makeCue)
    this.reducedMotion = options.reducedMotion ?? false
  }

  setReducedMotion(v: boolean): void {
    this.reducedMotion = v
  }

  isReducedMotion(): boolean {
    return this.reducedMotion
  }

  /** 上一次 ingest 因超出池容量而丢弃的 cue 数（性能护栏可观测）。 */
  getOverflow(): number {
    return this.overflow
  }

  /** 编排一批事件；返回复用数组，调用方不得长期持有。 */
  ingest(events: readonly BattleEvent[]): readonly PresentationCue[] {
    this.out.length = 0
    this.overflow = 0
    for (let i = 0; i < events.length; i++) this.emit(events[i])
    return this.out
  }

  /** 从池中取一个槽并写入；池满则丢弃并计数，绝不 new。 */
  private take(): PresentationCue | null {
    if (this.out.length >= this.pool.length) {
      this.overflow++
      return null
    }
    const cue = this.pool[this.out.length]
    this.out.push(cue)
    return cue
  }

  private static fill(
    cue: PresentationCue,
    kind: PresentationKind,
    value = 0,
    crit = false,
    advantage = false,
    element = '',
    sound = '',
  ): void {
    cue.kind = kind
    cue.value = value
    cue.crit = crit
    cue.advantage = advantage
    cue.element = element
    cue.sound = sound
  }

  private emit(e: BattleEvent): void {
    switch (e.type) {
      case 'hit': {
        const c = this.take()
        if (c) PresentationPlanner.fill(c, 'damageNumber', Number(e.damage), e.crit)
        const s = this.take()
        if (s) PresentationPlanner.fill(s, 'sound', 0, false, false, '', 'hit')
        // 顿帧是纯视觉表现（draw 层白闪），不暂停逻辑时钟 —— 否则会改
        // elapsedMs / replayHash（canvas.test.ts 守这条），见 note 的取舍说明。
        if (!this.reducedMotion) {
          const h = this.take()
          if (h) PresentationPlanner.fill(h, 'hitstop', e.crit ? 96 : 56, e.crit)
        }
        break
      }
      case 'reaction': {
        const c = this.take()
        if (c) {
          PresentationPlanner.fill(c, 'damageNumber', Number(e.damage), false, !e.resisted, e.reaction)
        }
        if (!this.reducedMotion) {
          const f = this.take()
          // 抗性反应强度更低：抗性本就该「看起来无效」，闪屏过强会误导玩家。
          if (f) {
            PresentationPlanner.fill(f, 'reactionFlash', e.resisted ? 0.28 : 0.6, false, !e.resisted, e.reaction)
          }
        }
        const s = this.take()
        if (s) PresentationPlanner.fill(s, 'sound', 0, false, false, '', 'reaction')
        break
      }
      case 'kill': {
        const c = this.take()
        if (c) PresentationPlanner.fill(c, 'deathFade', e.boss ? 1 : 0, false, false, '', '')
        break
      }
      case 'wave_start': {
        const c = this.take()
        if (c) PresentationPlanner.fill(c, 'summonFade', e.index, false, false, '', '')
        break
      }
      case 'won': {
        const s = this.take()
        if (s) PresentationPlanner.fill(s, 'sound', 0, false, false, '', 'win')
        break
      }
      case 'lost': {
        const s = this.take()
        if (s) PresentationPlanner.fill(s, 'sound', 0, false, false, '', 'lose')
        break
      }
      default:
        // fire/leak/terrain/card_* 等：视觉与音效已由既有层各自消费，本层不重复声明。
        break
    }
  }
}
