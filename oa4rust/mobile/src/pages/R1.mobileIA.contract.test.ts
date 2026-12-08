// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R1 移动端 IA RED→GREEN 契约（依据 t3/t5）：
 * MOB-TAB-1 tabBar 重排为 工作台/审批/通讯录/内容/我的；
 * MOB-FLOW-1 审批列表→发起→详情同领域闭环；
 * TOUCH-1 审批动作按钮满足 44×44px 最小触控目标；
 * MOB-SCOPE-1 我的页管理员只读系统概览入口。
 * 断言均为行为/结构意图，禁止通过删断言伪绿。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = resolve(import.meta.dirname, '..')
const read = (rel: string): string => readFileSync(resolve(src, rel), 'utf8')
const pages = JSON.parse(read('pages.json')) as {
  tabBar: { list: { pagePath: string; text: string }[] }
}
const processSource = read('pages/process/process.vue')
const mineSource = read('pages/mine/mine.vue')

describe('R1 移动端 IA 契约', () => {
  it('MOB-TAB-1: tabBar 五项按目标领域顺序重排且全为已注册页面', () => {
    expect(pages.tabBar.list).toEqual([
      { pagePath: 'pages/index/index', text: '工作台' },
      { pagePath: 'pages/process/process', text: '审批' },
      { pagePath: 'pages/contacts/contacts', text: '通讯录' },
      { pagePath: 'pages/doc/doc', text: '内容' },
      { pagePath: 'pages/mine/mine', text: '我的' },
    ])
  })

  it('MOB-FLOW-1: 审批页保留列表页签、发起入口与详情动作闭环', () => {
    for (const needle of [
      "const tabs: { key: TabKey; label: string }[] = [",
      "uni.navigateTo({ url: '/pages/process/start' })",
      "function openDetail(row: Record<string, unknown>, i: number) {",
      "processApi.completeTask(taskId, { opinion })",
      "processApi.rejectTask(taskId, { opinion })",
    ]) {
      expect(processSource, `审批闭环缺少锚点: ${needle}`).toContain(needle)
    }
  })

  it('TOUCH-1: 审批动作按钮具备 44px 最小触控尺寸', () => {
    expect(processSource).toMatch(/class="o2-cta-btn[^"]*is-danger/)
    expect(processSource).toMatch(/class="o2-cta-btn(?![^"]*is-danger)/)
    expect(processSource).toContain('.o2-cta-btn')
    const sharedCss = read('theme/mobile-components.css')
    expect(sharedCss).toMatch(/\.o2-cta-btn\s*\{[^}]*min-height:\s*var\(--touch-target-min\)/)
    expect(read('App.vue')).toMatch(/--touch-target-min:\s*44px/)
  })

  it('MOB-SCOPE-1: 我的页按管理员角色提供只读系统概览入口', () => {
    expect(mineSource).toContain('系统概览')
    expect(mineSource).toContain('systemOverview')
    expect(mineSource).toContain('groups.value')
  })

  it('MOB-TAB-1 兼容：9 宫格不得用 switchTab 跳非 tabBar 页', () => {
    const cells = read('pages/index/index.vue')
      .split('\n')
      .filter((l) => l.includes('class="cell ai-pressable"'))
    expect(cells.length).toBe(9)
    for (const leaf of ['/pages/attendance/attendance', '/pages/calendar/calendar', '/pages/browse/browse', '/pages/search/search', '/pages/recycle/recycle']) {
      expect(cells.some((l) => l.includes("goTab('" + leaf + "')")), leaf + ' 已移出 tabBar，宫格不得走 switchTab').toBe(false)
    }
  })
})