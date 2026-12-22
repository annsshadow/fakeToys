// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t535 ③ 元素反应的「命中叠层」纯逻辑测试（渲染侧新增，不动既有 cue 序列）。
 *
 * 为什么需要：damageNumber cue 此前只保留在编排层的语义里，渲染层每帧只画
 * 最新一发（其余靠既有 floats 弹窗），连续命中时前端看到的是数字闪一下就没了。
 * 叠层栈把最近 4 发按「越新越大越靠下」排开：既看得出单发数值，也看得出连发。
 */
import { describe, it, expect } from 'vitest'
import { DamagePopStack, DAMAGE_POP_CAPACITY, DAMAGE_POP_LIFE_MS } from './damagePopStack'

describe('DamagePopStack t535 叠层飘字', () => {
  it('新发在最下层且满字号，旧发被压到上层并缩小', () => {
    const s = new DamagePopStack()
    s.push(35)
    expect(s.size).toBe(1)
    expect(s.at(0)!.value).toBe(35)
    expect(s.at(0)!.offsetY).toBe(0)
    expect(s.at(0)!.scale).toBe(1)

    s.push(48)
    expect(s.size).toBe(2)
    expect(s.at(0)!.value).toBe(48) // 最新
    expect(s.at(1)!.value).toBe(35) // 上一发上浮
    expect(s.at(1)!.offsetY).toBeGreaterThan(s.at(0)!.offsetY)
    expect(s.at(1)!.scale).toBeLessThan(s.at(0)!.scale)
  })

  it(`最多保留 ${DAMAGE_POP_CAPACITY} 发：溢出时丢最旧的，不无限堆叠`, () => {
    const s = new DamagePopStack()
    for (let v = 1; v <= DAMAGE_POP_CAPACITY + 2; v++) s.push(v)
    expect(s.size).toBe(DAMAGE_POP_CAPACITY)
    // 最新的在最下层
    expect(s.at(0)!.value).toBe(DAMAGE_POP_CAPACITY + 2)
    expect(s.at(DAMAGE_POP_CAPACITY - 1)!.value).toBe(3)
    // 被挤出去的 1/2 不在栈里
    const values = Array.from({ length: s.size }, (_, i) => s.at(i)!.value)
    expect(values).not.toContain(1)
    expect(values).not.toContain(2)
    expect(s.at(DAMAGE_POP_CAPACITY)).toBeNull() // 越界永远 null，不读脏槽
  })

  it('对象池复用：槽位引用在多次 push 之间保持不变（零稳定帧分配）', () => {
    const s = new DamagePopStack()
    s.push(10)
    const slot0 = s.at(0)
    expect(slot0).toBeTruthy()
    for (let i = 0; i < 10; i++) s.push(i)
    // 同一个槽位对象被反复写入，不是每帧 new 一个
    expect(s.at(0)).toBe(slot0)
  })

  it('寿命到期后从栈里移除，且剩余项保持「新→旧」顺序', () => {
    const s = new DamagePopStack()
    s.push(10)
    s.push(20)
    s.push(30)
    s.advance(DAMAGE_POP_LIFE_MS - 1)
    expect(s.size).toBe(3) // 还没到期
    expect(s.at(0)!.value).toBe(30)
    s.advance(2)
    expect(s.size).toBe(0) // 同批全部到期（同一帧入栈）
  })

  it('分批入栈：只淘汰到期的旧项，新项不受牵连', () => {
    const s = new DamagePopStack()
    s.push(10)
    s.advance(DAMAGE_POP_LIFE_MS / 2)
    s.push(20)
    s.advance(DAMAGE_POP_LIFE_MS / 2 + 1)
    expect(s.size).toBe(1)
    expect(s.at(0)!.value).toBe(20)
  })

  it('入栈值必须是有限数：NaN/Infinity 归零，绝不把 NaN 写进画布文字', () => {
    const s = new DamagePopStack()
    s.push(Number.NaN)
    s.push(Number.POSITIVE_INFINITY)
    expect(s.at(0)!.value).toBe(0)
    expect(s.at(1)!.value).toBe(0)
  })
})
