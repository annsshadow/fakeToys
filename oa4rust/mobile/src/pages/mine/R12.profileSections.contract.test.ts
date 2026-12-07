// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t47 / R12 行为级契约：mine.vue 从平铺重组为
 * 「我的档案 → 快捷设置 → 系统概览（管理员只读）」三分区叙事。
 * 锚点切片 + 分区归属 + 交互真消费 + 字段按名读取 + 守卫锚点。
 * 删分区/交互旁路/位置拆分回退即变红；一屏回答「我是谁/我能改什么/系统状态」。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const P = readFileSync(resolve(import.meta.dirname, './mine.vue'), 'utf8')
const A_OPEN = `<view class="profile-section" role="region" aria-label="我的档案">`
const B_OPEN = `<view class="profile-section" role="region" aria-label="快捷设置">`
const C_OPEN = `<view v-if="systemOverview" class="profile-section overview-section" role="region" aria-label="系统概览">`

function between(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  const b = source.indexOf(end, a + 1)
  expect(a, 'missing start anchor: ' + start).toBeGreaterThanOrEqual(0)
  expect(b, 'missing end anchor: ' + end).toBeGreaterThan(a)
  return source.slice(a, b)
}

describe('t47 R12 我的页三分区契约', () => {
  const script = P.slice(0, P.indexOf('<template>'))
  const profile = between(P, A_OPEN, B_OPEN)
  const settings = between(P, B_OPEN, C_OPEN)
  const overview = P.slice(P.indexOf(C_OPEN), P.indexOf('</template>'))

  it('三分区语义锚点存在且顺序为 我的档案 → 快捷设置 → 系统概览', () => {
    const a = P.indexOf(A_OPEN)
    const b = P.indexOf(B_OPEN)
    const c = P.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(P).toContain('role="region"')
    expect(P).toContain('aria-label="我的档案"')
    expect(P).toContain('aria-label="快捷设置"')
    expect(P).toContain('aria-label="系统概览"')
  })

  it('档案区按名取值消费姓名/邮箱/手机/部门，禁位置拆分，保留 ai-brand-fill 主卡', () => {
    expect(profile).toContain('class="card ai-brand-fill"')
    expect(profile).toContain('session.user?.name')
    expect(profile).toContain('session.user?.email')
    expect(profile).toContain('session.user?.mobile')
    expect(profile).toContain('groups.join')
    expect(profile).not.toContain(".split(' · ')")
    expect(profile).not.toContain('parts[0]')
    expect(profile).not.toContain('parts[1]')
  })

  it('快捷设置区交互真消费：收藏跳转/推送/改密/主题切换+持久化/退出', () => {
    expect(settings).toContain('@tap="goCollect"')
    expect(settings).toContain('@tap="registerPush"')
    expect(settings).toContain('@tap="changePassword"')
    expect(settings).toContain('@tap="toggleTheme"')
    expect(settings).toContain('@keydown.enter="toggleTheme"')
    expect(settings).toContain('@tap="logout"')
    expect(script).toContain('themeDark.value = !themeDark.value')
    expect(script).toContain("uni.setStorageSync('oa_theme'")
    expect(script).toContain('feedback.success(themeDark.value')
    expect(script).toContain("uni.navigateTo({ url: '/pages/collect/collect' })")
  })

  it('系统概览区只读且 overviewOpen 真展开/收起，不改系统概览数据源', () => {
    expect(overview).toContain('overviewOpen = !overviewOpen')
    expect(overview).toContain('@keydown.enter="overviewOpen = !overviewOpen"')
    expect(overview).toContain('overviewSummary')
    expect(overview).toContain('role="note"')
    expect(overview).toContain('只读概览')
    expect(script).toContain('const systemOverview = computed(() => {')
    expect(script).toContain('const overviewSummary = computed(() => ({')
  })

  it('守卫零破坏：密码链/系统概览锚点/AI 品牌锚点/a11y/设计令牌保留', () => {
    expect(script).toContain('const pwdError = validateNewPassword(')
    expect(P.indexOf('await authApi.changePassword(')).toBeGreaterThan(P.indexOf('const pwdError = validateNewPassword('))
    expect(P).toContain('aria-label="旧密码"')
    expect(P).toContain('aria-label="新密码"')
    expect(P).toContain('aria-label="确认密码"')
    expect(P).toContain('systemOverview')
    expect(P).toContain('groups.value')
    expect(P).toMatch(/class="[^"]*\bai-[a-z-]+\b[^"]*"/)
    expect(P).not.toMatch(/color: #[0-9a-fA-F]{3,6}/)
    expect(P).not.toMatch(/background: #[0-9a-fA-F]{3,6}/)
  })
})
