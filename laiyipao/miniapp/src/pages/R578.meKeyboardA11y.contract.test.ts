// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R578 我的页 me.vue 裸 @click 伪按钮键盘可达契约（源码扫描）。
 * 修复形态：就地追加 role + tabindex=0 + 语义化 aria-label + @keydown.enter/.space.prevent 复用原 handler，
 * 业务 handler 一律不改（键鼠走同一条路径）。先例 R561–R576。
 *
 * 覆盖面：昵称保存/取消、保存防线、护盾开关、删除防线、挑战、密码确认/取消、升级确认/取消。
 * 文本输入框（昵称/旧口令/新口令/升级用户名/升级口令）是原生 input，不在本契约范围。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath, URL } from 'node:url'

const SRC = fileURLToPath(new URL('./me/me.vue', import.meta.url))
const source = readFileSync(SRC, 'utf8')

// 以属性锚点定位它所在的开标签（向前找 <，向后找 >），适配多行标签。
function tagAround(anchor: string): string {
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

describe('R578 me.vue 伪按钮键盘可达（核心）', () => {
  it('1 昵称保存/取消：动态 aria-label + aria-disabled，键鼠复用 submitNickname/cancelEditNickname', () => {
    const save = tagAround('@click="submitNickname"')
    hasA11y(save)
    handlers(save, 'submitNickname')
    expect(save).toContain(':aria-disabled="nicknameSubmitting"')
    expect(save).toMatch(/:aria-label="[^"]*nicknameSubmitting[^"]*"/)
    const cancel = tagAround('@click="cancelEditNickname"')
    hasA11y(cancel)
    handlers(cancel, 'cancelEditNickname')
  })

  it('2 保存防线：aria-label 保存当前构筑为防线，键鼠复用 saveDefense', () => {
    const tag = tagAround('@click="saveDefense"')
    hasA11y(tag)
    handlers(tag, 'saveDefense')
    expect(tag).toContain('aria-label="保存当前构筑为防线"')
  })

  it('3 护盾开关：aria-pressed 反映 shielded，键鼠复用 toggleShield', () => {
    const tag = tagAround('@click="toggleShield"')
    hasA11y(tag)
    handlers(tag, 'toggleShield')
    expect(tag).toContain(':aria-pressed="shielded"')
    expect(tag).toMatch(/:aria-label="shielded \?[^"]*:[^"]*"/)
  })

  it('4 删除防线：aria-label 删除防线，键鼠复用 onDeleteMyDefense', () => {
    const tag = tagAround('@click="onDeleteMyDefense"')
    hasA11y(tag)
    handlers(tag, 'onDeleteMyDefense')
    expect(tag).toContain('aria-label="删除防线"')
  })

  it('5 挑战：aria-disabled 覆盖不可挑战/快照不完整/模拟中，键鼠复用 challenge(c)', () => {
    const tag = tagAround('@click="challenge(c)"')
    hasA11y(tag)
    handlers(tag, 'challenge(c)')
    expect(tag).toMatch(/:aria-disabled="[^"]*can_challenge[^"]*snapshotOk\(c\)[^"]*"/)
    expect(tag).toMatch(/:aria-label="[^"]*owner_name[^"]*"/)
  })

  it('6 修改密码确认/取消：键鼠复用 submitPassword/cancelPassword', () => {
    const ok = tagAround('@click="submitPassword"')
    hasA11y(ok)
    handlers(ok, 'submitPassword')
    expect(ok).toMatch(/:aria-disabled="[^"]*passwordSubmitting[^"]*"/)
    const cancel = tagAround('@click="cancelPassword"')
    hasA11y(cancel)
    handlers(cancel, 'cancelPassword')
  })

  it('7 升级账号确认/取消：键鼠复用 submitUpgrade/cancelUpgrade', () => {
    const ok = tagAround('@click="submitUpgrade"')
    hasA11y(ok)
    handlers(ok, 'submitUpgrade')
    expect(ok).toMatch(/:aria-disabled="[^"]*upgradeSubmitting[^"]*"/)
    const cancel = tagAround('@click="cancelUpgrade"')
    hasA11y(cancel)
    handlers(cancel, 'cancelUpgrade')
  })

  it('8 全页兜底：me.vue 中任何 <view>/<text> 带 @click 的开标签都带 role=button + tabindex=0', () => {
    const tags = source.match(/<(?:view|text)\b[^>]*@click[^>]*>/g) || []
    expect(tags.length).toBeGreaterThan(0)
    for (const tag of tags) {
      expect(tag, `裸 @click 未可达：${tag.slice(0, 120)}`).toContain('role="button"')
      expect(tag, `缺 tabindex：${tag.slice(0, 120)}`).toContain('tabindex="0"')
    }
  })

  it('9 不引入分叉逻辑：每个 @keydown handler 都同时是某个 @click 的 handler', () => {
    const clickHandlers = new Set([...source.matchAll(/@click="([^"]+)"/g)].map((m) => m[1]))
    const keyHandlers = [...source.matchAll(/@keydown(?:\.enter|\.space\.prevent)="([^"]+)"/g)].map((m) => m[1])
    expect(keyHandlers.length).toBeGreaterThan(0)
    for (const h of keyHandlers) expect(clickHandlers, `键盘 handler 与点击逻辑分叉：${h}`).toContain(h)
  })
})
