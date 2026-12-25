// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R579 其余页面裸 @click 伪按钮键盘可达契约（源码扫描；续 R578 我的页）。
 * 修复形态：就地追加 role + tabindex=0 + 语义化 aria-label + @keydown.enter/.space.prevent 复用原 handler，
 * 业务 handler 一律不改（键鼠走同一条路径）。先例 R561–R578。
 *
 * 覆盖面（t354 全站扫描后的真正缺口）：
 * - 背包 bag.vue：出战槽「移除」、装备「装备/卸下」；
 * - 登录 login.vue：口令显隐、登录按钮。
 * 其余命中不入本契约：
 * - 专精 mastery.vue 重铸/节点、商城 shop.vue 购买链接：已被 r99/r100/R574 的排除项契约锁定
 *   （三态视觉与权威单入口语义），本任务不改；
 * - 敌人 enemies.vue 反应名：同页已有 .resist-toggle 键盘等价入口（防双 Tab 停靠）。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath, URL } from 'node:url'

const BAG = fileURLToPath(new URL('./bag/bag.vue', import.meta.url))
const LOGIN = fileURLToPath(new URL('./login/login.vue', import.meta.url))
const bagSource = readFileSync(BAG, 'utf8')
const loginSource = readFileSync(LOGIN, 'utf8')

// 以属性锚点定位它所在的开标签（向前找 <，向后找 >），适配多行标签。
function tagAround(source: string, anchor: string): string {
  const i = source.indexOf(anchor)
  if (i < 0) return ''
  const start = source.lastIndexOf('<', i)
  const end = source.indexOf('>', i)
  if (start < 0 || end < 0) return ''
  return source.slice(start, end + 1)
}

function hasA11y(tag: string): void {
  expect(tag).toContain('role="button"')
  expect(tag).toContain('tabindex="0"')
  expect(tag).toMatch(/aria-label=|:aria-label="/)
}

// 键鼠复用同一个 handler 表达式：不接受另写一套键盘逻辑。
function handlers(tag: string, handler: string): void {
  expect(tag).toContain(`@click="${handler}"`)
  expect(tag).toContain(`@keydown.enter="${handler}"`)
  expect(tag).toContain(`@keydown.space.prevent="${handler}"`)
}

describe('R579 bag/login 伪按钮键盘可达（核心）', () => {
  it('1 背包出战槽「移除」：键鼠复用 clearSlot(i - 1)', () => {
    const tag = tagAround(bagSource, '@click="clearSlot(i - 1)"')
    hasA11y(tag)
    handlers(tag, 'clearSlot(i - 1)')
  })

  it('2 装备「装备/卸下」：aria-disabled 反映 equipping，键鼠复用 equip/unequip(e.id)', () => {
    const eq = tagAround(bagSource, '@click="equip(e.id)"')
    hasA11y(eq)
    handlers(eq, 'equip(e.id)')
    expect(eq).toContain(':aria-disabled="equipping"')
    const un = tagAround(bagSource, '@click="unequip(e.id)"')
    hasA11y(un)
    handlers(un, 'unequip(e.id)')
    expect(un).toContain(':aria-disabled="equipping"')
  })

  it('3 登录页口令显隐：aria-pressed 反映 showPassword，键鼠复用同一翻转表达式', () => {
    const tag = tagAround(loginSource, '@click="showPassword = !showPassword"')
    hasA11y(tag)
    handlers(tag, 'showPassword = !showPassword')
    expect(tag).toContain(':aria-pressed="showPassword"')
  })

  it('4 登录按钮：aria-disabled 覆盖提交中/空表单，键鼠复用 submit', () => {
    const tag = tagAround(loginSource, '@click="submit"')
    hasA11y(tag)
    handlers(tag, 'submit')
    // 与视觉 btn-dim 同表达式：提交中或表单不完整时 aria-disabled 为真（具体变量名不入契约）。
    expect(tag).toMatch(/:aria-disabled="[^"]*submitting[^"]*username[^"]*"/)
  })

  it('5 全页兜底：bag/login 中任何 <view>/<text> 带 @click 的开标签都带 role=button + tabindex=0', () => {
    const pages: Array<[string, string]> = [
      ['bag.vue', bagSource],
      ['login.vue', loginSource],
    ]
    for (const [name, source] of pages) {
      const tags = source.match(/<(?:view|text)\b[^>]*@click[^>]*>/g) || []
      expect(tags.length).toBeGreaterThan(0)
      for (const tag of tags) {
        expect(tag, `${name} 裸 @click 未可达：${tag.slice(0, 120)}`).toContain('role="button"')
        expect(tag, `${name} 缺 tabindex：${tag.slice(0, 120)}`).toContain('tabindex="0"')
      }
    }
  })

  it('6 不引入分叉逻辑：每个 @keydown handler 都同时是某个 @click 的 handler', () => {
    for (const source of [bagSource, loginSource]) {
      const clickHandlers = new Set([...source.matchAll(/@click="([^"]+)"/g)].map((m) => m[1]))
      const keyHandlers = [...source.matchAll(/@keydown(?:\.enter|\.space\.prevent)="([^"]+)"/g)].map((m) => m[1])
      expect(keyHandlers.length).toBeGreaterThan(0)
      for (const h of keyHandlers) expect(clickHandlers, `键盘 handler 与点击逻辑分叉：${h}`).toContain(h)
    }
  })
})
