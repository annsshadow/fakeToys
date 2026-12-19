// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 真实缺陷回归（t214）：based_on / evidence 的英文技术标识直接上屏。
 *
 * 服务端把这些标识当机器可读契约下发（advice_action.go / recommendation_impact.go
 * 的 Source、Window、BasedOn），玩家却直接看到：
 *   - 「依据：battle_records · /config(v=7)」
 *   - 「battle_records · 7d」
 *   - 「依据 battle_records.elements_used：一键换上…」
 *
 * 修法：labels.ts 单一来源映射（sourceName / windowName / basedOnNames），
 * 未知标识原样返回（fail loud，不吞成空串或「未知」）。
 *
 * 本文件同时是守卫：模板里再出现裸插值 / 直接 join 就变红。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import * as labels from '@/utils/labels'

const src = (rel: string) => readFileSync(resolve(process.cwd(), 'src', rel), 'utf8')

/**
 * 取 labels 的映射函数。
 * 未导出时先用断言失败报错（可读的 RED 原文），而不是 TypeError。
 */
function fn(name: string): (...args: any[]) => any {
  const f = (labels as unknown as Record<string, unknown>)[name]
  expect(typeof f, `labels.ts 必须导出 ${name}`).toBe('function')
  return f as (...args: any[]) => any
}

const EVIDENCE_PAGES = [
  'pages/equipment/equipment.vue',
  'subPackages/extra/pages/skills/skills.vue',
  'pages/reactions/reactions.vue',
]
const BASED_ON_PAGES = ['pages/battles/battles.vue', 'pages/reactions/reactions.vue']

describe('based_on / evidence 英文标识不得裸上屏（守卫）', () => {
  it('evidence 的 source / window 必须过映射函数', () => {
    for (const p of EVIDENCE_PAGES) {
      const text = src(p)
      expect(text, `${p} 不得裸插值 {{ ev.source }}`).not.toMatch(/\{\{\s*ev\.source\s*\}\}/)
      expect(text, `${p} 不得裸插值 {{ ev.window }}`).not.toMatch(/\{\{\s*ev\.window\s*\}\}/)
      expect(text, `${p} 必须用 sourceName(ev.source)`).toContain('sourceName(ev.source)')
      expect(text, `${p} 必须用 windowName(ev.window)`).toContain('windowName(ev.window)')
    }
  })

  it('based_on 不得直接 join 上屏', () => {
    for (const p of BASED_ON_PAGES) {
      const text = src(p)
      expect(text, `${p} 不得 basedOn.join 直接拼接`).not.toMatch(/basedOn(\?)?\.join\(/)
      expect(text, `${p} 必须用 basedOnNames(`).toContain('basedOnNames(')
    }
  })

  it('basedOn[0] 单值展示也必须过映射函数', () => {
    const text = src('pages/battles/battles.vue')
    expect(text, '不得裸插值 basedOn[0]').not.toMatch(/\{\{\s*r14Advice\.basedOn\[0\]\s*\}\}/)
    expect(text, '必须用 sourceName(r14Advice.basedOn[0]').toContain('sourceName(r14Advice.basedOn[0]')
  })
})

describe('labels.ts 中文映射（单一来源）', () => {
  it('sourceName 映射服务端实际下发的 source 标识', () => {
    const m = fn('sourceName')
    expect(m('battle_records')).toBe('战报')
    expect(m('battle_records.elements_used')).toBe('战报·元素使用')
    expect(m('battle_records.reactions_used')).toBe('战报·反应触发')
    expect(m('user_skills')).toBe('技能持有')
    expect(m('user_equipment')).toBe('装备持有')
    expect(m('build.attacker')).toBe('当前出战配置')
    expect(m('domain.damage.go')).toBe('伤害公式')
    expect(m('battles')).toBe('对战记录')
    expect(m('dashboard')).toBe('总览面板')
    expect(m('profile')).toBe('账号档案')
    expect(m('config')).toBe('配置')
    expect(m('/config')).toBe('配置')
    expect(m('rule_only')).toBe('纯规则')
    expect(m('source=battle')).toBe('来源：战斗页')
    expect(m('source=reactions')).toBe('来源：反应图鉴')
  })

  it('sourceName 对带版本号的配置标识保留版本（前缀 + 版本解析，不是精确查表）', () => {
    const m = fn('sourceName')
    expect(m('config:v12'), 'config:v12').toContain('配置')
    expect(m('config:v12'), 'config:v12').toContain('v12')
    expect(m('/config(v=abc)'), '/config(v=abc)').toContain('配置')
    expect(m('/config(v=abc)'), '/config(v=abc)').toContain('abc')
    expect(m('config'), '无版本号时只有「配置」').toBe('配置')
  })

  it('sourceName 未知标识原样返回（fail loud，不吞值）', () => {
    const m = fn('sourceName')
    expect(m('brand_new_source')).toBe('brand_new_source')
    expect(m('battle_records.brand_new_field')).toBe('battle_records.brand_new_field')
    expect(m('')).toBe('')
  })

  it('windowName 映射时间窗口', () => {
    const m = fn('windowName')
    expect(m('7d')).toBe('近 7 日')
    expect(m('30d')).toBe('近 30 日')
    expect(m('1d')).toBe('今日')
    expect(m('current')).toBe('当前')
    expect(m('brand_new_window')).toBe('brand_new_window')
    expect(m('')).toBe('')
  })

  it('basedOnNames 逐项映射后用「 · 」拼接', () => {
    const m = fn('basedOnNames')
    expect(m(['battle_records.elements_used', '/config(v=7)'])).toBe('战报·元素使用 · 配置 v7')
    expect(m(['battle_records', 'source=battle'])).toBe('战报 · 来源：战斗页')
    expect(m([])).toBe('')
    expect(m(undefined)).toBe('')
  })
})
