// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t535 ③ 叠层伤害飘字栈（渲染侧消费 damageNumber cue）。
 *
 * 背景：编排层早就有 damageNumber cue 与对象池复用契约，但渲染层一直没接 ——
 * 连续命中时每帧只画最新一发，玩家看到的是数字闪一下就没。
 *
 * 语义（固定容量 4，零稳定帧分配）：
 *  - `at(0)` 永远是最新一发：贴锚点、满字号；
 *  - 更旧的一发被顶到上一层：上浮、缩小 → 看得出「几连击 + 每发多少」；
 *  - 溢出丢弃最旧一发（玩家只关心最近几发，画布不会被数字糊满）。
 * 只做布局与寿命，不碰画布；绘制在 BattleRenderer.drawPresentationOverlay。
 */
export const DAMAGE_POP_CAPACITY = 4
export const DAMAGE_POP_LIFE_MS = 480
/** 相邻两层的垂直间距（CSS 像素）。 */
export const DAMAGE_POP_STACK_STEP_Y = 16
/** 每压一层缩小的比例，最小字号不低于 0.6。 */
export const DAMAGE_POP_SCALE_STEP = 0.12

export interface DamagePop {
  value: number
  offsetY: number
  scale: number
  lifeMs: number
}

export class DamagePopStack {
  private readonly slots: DamagePop[]
  private count = 0

  constructor(capacity: number = DAMAGE_POP_CAPACITY) {
    this.slots = Array.from({ length: Math.max(1, capacity) }, () => ({
      value: 0,
      offsetY: 0,
      scale: 1,
      lifeMs: 0,
    }))
  }

  get size(): number {
    return this.count
  }

  /**
   * 入栈一发伤害数字。槽位对象是复用的：只改写字段，不重建（零分配）。
   * 非法数值（NaN/Infinity）归零 —— 画布上绝不出现 "NaN"。
   */
  push(value: number): DamagePop {
    const n = Number.isFinite(value) ? Math.max(0, Math.round(value)) : 0
    // 先把旧值整体后移一位，最旧的（capacity-1）被挤出丢弃。
    for (let i = this.slots.length - 1; i > 0; i--) {
      const prev = this.slots[i - 1]!
      const cur = this.slots[i]!
      cur.value = prev.value
      cur.offsetY = prev.offsetY
      cur.scale = prev.scale
      cur.lifeMs = prev.lifeMs
    }
    const top = this.slots[0]!
    top.value = n
    top.offsetY = 0
    top.scale = 1
    top.lifeMs = DAMAGE_POP_LIFE_MS
    if (this.count < this.slots.length) this.count++
    // 重排布局：越旧越靠上、越小（见文件头语义）。
    for (let i = 0; i < this.count; i++) {
      const slot = this.slots[i]!
      slot.offsetY = i * DAMAGE_POP_STACK_STEP_Y
      slot.scale = Math.max(0.6, 1 - i * DAMAGE_POP_SCALE_STEP)
    }
    return top
  }

  /** 推进寿命；过期的从栈里剔除并保持「新→旧」顺序（写指针压缩，不分配）。 */
  advance(dtMs: number): void {
    const dt = Number.isFinite(dtMs) ? Math.max(0, dtMs) : 0
    let write = 0
    for (let read = 0; read < this.count; read++) {
      const slot = this.slots[read]!
      slot.lifeMs -= dt
      if (slot.lifeMs <= 0) continue
      if (write !== read) {
        const dst = this.slots[write]!
        dst.value = slot.value
        dst.offsetY = slot.offsetY
        dst.scale = slot.scale
        dst.lifeMs = slot.lifeMs
      }
      write++
    }
    this.count = write
  }

  /** 第 index 层（0 = 最新）；越界返回 null，调用方无需额外判空。 */
  at(index: number): DamagePop | null {
    if (index < 0 || index >= this.count) return null
    return this.slots[index]!
  }
}
