// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R81 设计中心假指标/假刷新按钮诚实化契约（jsdom 行为级活断言，禁纯静态放过）。
 * 根因：DesignCenterApp.vue 硬编码 totalRoutes=3092/coveredRoutes=2847/activeViews=30，
 * 覆盖率 92% 由二者算出；刷新按钮 refreshAll 只把两值重设回原常数=全 no-op；
 * 与 main.ts 实有 169 条 path 严重不符，后端无路由统计端点。
 * 方案 A（纯删除）：删假统计栏 + no-op 刷新按钮 + 相关 refs + 假承诺 subtitle，回归纯导航页。
 * 禁自证：真挂载组件断言按钮/假数字不进 DOM、两导航卡 href 仍真、图标 a11y 仍在。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const DIR = import.meta.dirname
const V = resolve(DIR, 'DesignCenterApp.vue')
const MAIN = resolve(DIR, '../main.ts')
const ICON = resolve(DIR, 'DesignCenterApp.iconA11y.contract.test.ts')
const R74 = resolve(DIR, 'R74.designCenterLinks.contract.test.ts')
const src = () => readFileSync(V, 'utf8')

const LIVE = ['/app/admin/cms-xform', '/app/admin/cms-script-designer']
const DEAD = ['/app/admin/cms-xform-designer', '/app/admin/script-designer']

/** 从组件源码 allDesigners = ref([...]) 提取真实卡片数据（纯字面量安全求值）。 */
function realCards(): Record<string, unknown>[] {
  const s = src()
  const start = s.indexOf('allDesigners')
  if (start < 0) throw new Error('allDesigners not found')
  const open = s.indexOf('([', start) + 1
  const close = s.indexOf('])', open)
  if (open < 0 || close < 0) throw new Error('allDesigners array bounds not found')
  return new Function('return (' + s.slice(open, close + 1) + ')')() as Record<string, unknown>[]
}

/** jsdom 真挂载组件，AdminPageHeader 用槽位 shim 保留子元素渲染。 */
async function mountView() {
  const { default: View } = await import('./DesignCenterApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('AdminPageHeader', {
    setup(_p: any, { slots }: any) { return () => h('div', slots.default?.()) },
  })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

describe('R81 设计中心假指标/假刷新按钮诚实化：jsdom 行为级活断言', () => {
  it('①源码级诚实化：假指标标识符/no-op刷新/统计栏/假承诺全清零，无 skip', () => {
    const s = src()
    for (const token of ['totalRoutes', 'coveredRoutes', 'activeViews', 'coveragePct', 'showStats', 'refreshAll', 'stats-bar', '刷新状态', '全链路覆盖']) {
      expect(s, '假状态残留：' + token).not.toContain(token)
    }
    expect(s, '硬编码假路由数必须清零').not.toMatch(/ref\((3092|2847|30)\)/)
    expect(s, '禁 it.skip 软化').not.toMatch(/it\.skip|describe\.skip/)
  })

  it('②决定性 DOM（旧实现必红）：真挂载后无刷新/统计按钮、无假数字文案进 DOM', async () => {
    const { host, app } = await mountView()
    const buttons = Array.from(host.querySelectorAll('button'))
    const buttonText = buttons.map((b) => (b.textContent ?? '').trim()).join('|')
    expect(buttonText, 'no-op 刷新按钮必须移除').not.toContain('刷新状态')
    expect(buttonText, '假统计开关按钮必须移除').not.toContain('统计')
    expect(host.querySelectorAll('.stats-bar').length, '假统计栏不得渲染').toBe(0)
    const text = host.textContent ?? ''
    for (const fake of ['3092', '2847', '92%', '活跃视图', '总路由', '已实现', '覆盖率']) {
      expect(text, '假指标不得进 DOM：' + fake).not.toContain(fake)
    }
    app.unmount(); host.remove()
  })

  it('③导航卡 href DOM 真值（R74 零回归）：两卡 href 精确，死链零命中', async () => {
    const { host, app } = await mountView()
    const wanted = new Set(['XFORM设计', '脚本设计器'])
    const anchors = Array.from(host.querySelectorAll('a.nav-card')).filter((a) =>
      wanted.has(a.querySelector('.nc-title')?.textContent?.trim() ?? ''),
    ) as HTMLAnchorElement[]
    expect(anchors.length, '两导航卡必须仍渲染').toBe(2)
    expect(anchors.map((a) => a.getAttribute('href'))).toEqual(LIVE)
    for (const a of anchors) {
      const href = a.getAttribute('href') ?? ''
      expect(DEAD.includes(href), '不能出现死链：' + href).toBe(false)
    }
    app.unmount(); host.remove()
  })

  it('④图标 a11y 零回归（iconA11y 契约）：搜索框 aria-label 进 DOM，图标按钮 aria-label 源码保留', async () => {
    const { host, app } = await mountView()
    const search = host.querySelector('.search-input')
    expect(search, '搜索框必须渲染').toBeTruthy()
    expect(search?.getAttribute('aria-label'), '搜索框可访问名缺失').toBe('搜索设计器')
    const s = src()
    expect(s, '关闭清单图标按钮 aria-label 必须保留').toContain('aria-label="关闭设计器清单"')
    app.unmount(); host.remove()
  })

  it('⑤核心导航数据零改：allDesigners 14 卡 + 目标卡 href 真值', () => {
    const cards = realCards()
    expect(cards.length, 'allDesigners 卡片数不得变').toBe(14)
    const xf = cards.find((c) => c.id === 'xform')
    const sc = cards.find((c) => c.id === 'script')
    expect(xf?.href).toBe('/app/admin/cms-xform')
    expect(sc?.href).toBe('/app/admin/cms-script-designer')
    for (const c of [xf, sc]) {
      for (const k of ['id', 'name', 'icon', 'desc', 'path', 'href', 'status', 'statusText']) {
        expect(Object.prototype.hasOwnProperty.call(c!, k), '字段缺失：' + k).toBe(true)
      }
    }
  })

  it('⑥三点实证 N/A 诚实 + 守卫契约未软化：纯前端删除无端点/字段/id域改动', () => {
    const main = readFileSync(MAIN, 'utf8')
    expect(main, '兜底路由应保留供其它死链使用').toContain("path: '/:pathMatch(.*)*', redirect: '/login'")
    const icon = readFileSync(ICON, 'utf8')
    const r74 = readFileSync(R74, 'utf8')
    expect(icon, 'iconA11y 守卫不得软化').not.toMatch(/it\.skip|describe\.skip/)
    expect(r74, 'R74 守卫不得软化').not.toMatch(/it\.skip|describe\.skip/)
    expect(r74, 'R74 href 断言仍在').toContain(':href="d.href"')
  })
})
