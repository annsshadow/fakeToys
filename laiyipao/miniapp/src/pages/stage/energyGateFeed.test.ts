// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t535 ④ 体力门禁反馈文案的纯逻辑。
 *
 * stage.vue 现在只在体力不足时弹一次 toast（瞬间消失），按钮本身没有
 * 任何变化 —— 连点没反应、也不知道差多少。这里产出可常驻的文案，
 * 数字全部来自真实钱包与关卡配置，不写死。
 */
import { describe, it, expect } from 'vitest'
import { energyGateFeedback } from './energyGateFeed'

describe('energyGateFeedback t535 体力不足反馈', () => {
  it('0/6 体力：blocked，文案写清缺多少（连点有用）', () => {
    const fb = energyGateFeedback(6, 0)
    expect(fb.blocked).toBe(true)
    expect(fb.text).toContain('体力不足')
    expect(fb.text).toContain('还需 6 体力')
    expect(fb.text).toContain('本次 6')
    expect(fb.text).toContain('当前 0')
  })

  it('差额按真实数值算：3/6 → 还需 3', () => {
    const fb = energyGateFeedback(6, 3)
    expect(fb.blocked).toBe(true)
    expect(fb.text).toContain('还需 3 体力')
  })

  it('刚好够 / 富余：不弹任何提示文案', () => {
    expect(energyGateFeedback(6, 6)).toEqual({ blocked: false, text: '' })
    expect(energyGateFeedback(6, 30)).toEqual({ blocked: false, text: '' })
  })

  it('非法输入（NaN/负数）夹到 0：不产出 NaN 文案，也不误报 blocked', () => {
    expect(energyGateFeedback(Number.NaN, 0)).toEqual({ blocked: false, text: '' })
    expect(energyGateFeedback(-3, 5)).toEqual({ blocked: false, text: '' })
    const fb = energyGateFeedback(6, Number.NaN)
    expect(fb.blocked).toBe(true)
    expect(fb.text).not.toContain('NaN')
  })
})
