// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t535 ③ 结算星级的入场节奏（纯逻辑）。
 *
 * 现状：`.stars-big` 三颗星在结算面板弹出的同一帧同时出现，玩家说不出
 * 「我拿了几星」——三星和两星只是少一颗亮星。这里按星级给逐星错峰入场，
 * 星级越高节奏越足；reduced-motion 环境下直接关掉动画（无障碍要求）。
 */
import { describe, it, expect } from 'vitest'
import { settleRatingMotion } from './settleRatingMotion'

describe('settleRatingMotion t535 星级入场节奏', () => {
  it('三星：rating-gain-3，逐星错峰 70ms', () => {
    const m = settleRatingMotion(3, false)
    expect(m.className).toBe('rating-gain-3')
    expect(m.starDelaysMs).toEqual([0, 70, 140])
  })

  it('两星：rating-gain-2，节奏比三星轻（55ms）', () => {
    const m = settleRatingMotion(2, false)
    expect(m.className).toBe('rating-gain-2')
    expect(m.starDelaysMs).toEqual([0, 55, 110])
  })

  it('一星：rating-gain-1，单星直接亮，不加错峰', () => {
    const m = settleRatingMotion(1, false)
    expect(m.className).toBe('rating-gain-1')
    expect(m.starDelaysMs).toEqual([0, 0, 0])
  })

  it('0 星 / 非法星级：rating-static，不表演（没星可亮）', () => {
    expect(settleRatingMotion(0, false)).toEqual({ className: 'rating-static', starDelaysMs: [0, 0, 0] })
    expect(settleRatingMotion(Number.NaN, false)).toEqual({ className: 'rating-static', starDelaysMs: [0, 0, 0] })
    expect(settleRatingMotion(-2, false)).toEqual({ className: 'rating-static', starDelaysMs: [0, 0, 0] })
  })

  it('reduced-motion：一律 rating-static，零延迟（不因星级加动画）', () => {
    for (const stars of [0, 1, 2, 3]) {
      const m = settleRatingMotion(stars, true)
      expect(m.className).toBe('rating-static')
      expect(m.starDelaysMs).toEqual([0, 0, 0])
    }
  })

  it('星级上限夹到 3；越界不产出负延迟', () => {
    const m = settleRatingMotion(9, false)
    expect(m.className).toBe('rating-gain-3')
    expect(m.starDelaysMs.every((d) => d >= 0)).toBe(true)
  })
})
