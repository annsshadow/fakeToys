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
 * summonFade / impactBurst / combo 这些 cue 增强已有画面，不改战斗规则、不改数值、
 * 不改逻辑时钟。三档反应（普通/抗性/免疫）与连击数全部从现有事件字段推导：
 * BattleEvent 没有 combo / immune 字段，本层绝不反向要求引擎加字段（零规则改动）。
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
  | 'impactBurst'
  | 'combo'

/**
 * 反应视觉档位：0=免疫（resisted 且伤害为 0）、1=抗性（resisted 且伤害>0）、
 * 2=普通（未抵抗）。颜色与衰减曲线由 canvas 按 tier 区分，本层只给档位。
 */
export type ReactionTier = 0 | 1 | 2

/**
 * 扁平 cue 结构：字段语义由 kind 决定，结构统一便于对象池复用。
 * 这不是 discriminated union —— 池化需要「形状一致、只改值」。
 */
export interface PresentationCue {
  kind: PresentationKind
  /** damageNumber: 伤害数值；hitstop: 时长 ms；reactionFlash: 0..1 强度；impactBurst: 伤害；combo: 连击数 */
  value: number
  /** damageNumber: 暴击（影响样式）；impactBurst: 暴击（爆点更大） */
  crit: boolean
  /** damageNumber: 克制/反应（影响样式）；reactionFlash: !resisted */
  advantage: boolean
  /** reactionFlash: 反应 key（决定边缘色兜底） */
  element: string
  /** sound: 音效名（与 sfx.ts 的 SfxName 对齐） */
  sound: string
  /** reactionFlash: 视觉档位（颜色/衰减曲线）；其余 cue 不填，canvas 侧有兜底 */
  tier?: ReactionTier
}

export interface PresentationOptions {
  /**
   * 低动效开关：关闭顿帧、屏幕边缘闪、受击爆点、连击动画，保留伤害数字与音效。
   * 默认 false（与既有表现一致）；可由 setStorage('lyp_reduced_motion') 驱动。
   */
  reducedMotion?: boolean
}

/** 单次 tick 的表现槽上限：超出即丢弃并计入 overflow，绝不临时分配。 */
const DEFAULT_CAPACITY = 128

/** 反应强度三档：普通 > 抗性 > 免疫（免疫本就该「看起来无效」）。 */
const REACTION_INTENSITY: Record<ReactionTier, number> = { 2: 0.6, 1: 0.28, 0: 0.12 }

function makeCue(): PresentationCue {
  return {
    kind: 'damageNumber', value: 0, crit: false, advantage: false, element: '', sound: '', tier: 0,
  }
}

/** 从一份 reaction 事件推导视觉档位（零规则改动，只看现有字段）。 */
export function reactionTier(e: Extract<BattleEvent, { type: 'reaction' }>): ReactionTier {
  if (!e.resisted) return 2
  return e.damage === 0n ? 0 : 1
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
  /** 连续命中数（跨 tick 累积；被中断事件清零），用于连击微交互。 */
  private comboCount = 0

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

  /** dropped 语义别名：性能护栏断言「池容量内不新增分配」时可直读。 */
  get dropped(): number {
    return this.overflow
  }

  /** 当前连续命中数（连击微交互的可观测状态；纯表现，不进引擎）。 */
  get combo(): number {
    return this.comboCount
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
    tier: ReactionTier = 0,
  ): void {
    cue.kind = kind
    cue.value = value
    cue.crit = crit
    cue.advantage = advantage
    cue.element = element
    cue.sound = sound
    cue.tier = tier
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
          // 受击爆点：命中帧的像素层反馈（canvas 画 fillRect+阴影），低动效关闭。
          const b = this.take()
          if (b) PresentationPlanner.fill(b, 'impactBurst', Number(e.damage), e.crit)
        }
        // 连击：连续命中 +1，低动效下不产动画 cue（但 combo 计数仍维护，便于恢复时对齐）。
        this.comboCount++
        if (!this.reducedMotion && this.comboCount >= 2) {
          const cb = this.take()
          if (cb) PresentationPlanner.fill(cb, 'combo', this.comboCount)
        }
        break
      }
      case 'reaction': {
        const tier = reactionTier(e)
        const c = this.take()
        if (c) {
          PresentationPlanner.fill(c, 'damageNumber', Number(e.damage), false, !e.resisted, e.reaction, '', tier)
        }
        if (!this.reducedMotion) {
          const f = this.take()
          if (f) {
            PresentationPlanner.fill(f, 'reactionFlash', REACTION_INTENSITY[tier], false, !e.resisted, e.reaction, '', tier)
          }
        }
        const s = this.take()
        if (s) PresentationPlanner.fill(s, 'sound', 0, false, false, '', 'reaction')
        break
      }
      case 'kill': {
        this.comboCount = 0
        const c = this.take()
        if (c) PresentationPlanner.fill(c, 'deathFade', e.boss ? 1 : 0, false, false, '', '')
        break
      }
      case 'wave_start': {
        this.comboCount = 0
        const c = this.take()
        if (c) PresentationPlanner.fill(c, 'summonFade', e.index, false, false, '', '')
        break
      }
      case 'leak': {
        // 防线掉血打断连击（纯表现，不改引擎的 leak 事件语义）。
        this.comboCount = 0
        break
      }
      case 'won': {
        this.comboCount = 0
        const s = this.take()
        if (s) PresentationPlanner.fill(s, 'sound', 0, false, false, '', 'win')
        break
      }
      case 'lost': {
        this.comboCount = 0
        const s = this.take()
        if (s) PresentationPlanner.fill(s, 'sound', 0, false, false, '', 'lose')
        break
      }
      default:
        // fire/terrain/card_* 等：视觉与音效已由既有层各自消费，本层不重复声明。
        break
    }
  }
}
