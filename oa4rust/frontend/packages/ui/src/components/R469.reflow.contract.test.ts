// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R469 PC 窄视口 Reflow 契约：移动端侧栏默认抽屉隐藏、内容回流占满视口。
 *
 * 缺陷证据（R468 甄别）：320px 视口下 .app-shell.mobile .sidebar 无条件
 * transform:translateX(0) 让 280px 侧栏常驻；.topbar/.content 仍叠加
 * margin-left:var(--sidebar-width) 240px，主内容仅剩 80px 文字碎片。
 *
 * t763：JS 那一半（drawer-open 类绑定、mobileDrawerOpen 状态、toggleSidebar 的移动/桌面分支）
 * 改为**真挂载 AppShell 的行为断言**（jsdom 可观测：类名与折叠态）。媒体查询/transform/
 * margin 那三条仍是 CSS，jsdom 无布局引擎 ⇒ 保留源码判据，交给 t760 审计推荐的浏览器 spec。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent, h, nextTick, type App as VueApp } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { createPinia } from 'pinia'
import AppShell from './AppShell.vue'

const source = readFileSync(resolve(import.meta.dirname, 'AppShell.vue'), 'utf8')

/** 提取 @media (max-width: 768px) 整块（含花括号配平） */
function mediaBlock(src: string): string {
  const m = src.match(/@media\s*\(\s*max-width:\s*768px\s*\)\s*\{/)
  if (!m || m.index === undefined) return ''
  const start = m.index + m[0].length - 1
  let depth = 0
  for (let i = start; i < src.length; i++) {
    if (src[i] === '{') depth++
    else if (src[i] === '}') {
      depth--
      if (depth === 0) return src.slice(start, i + 1)
    }
  }
  return ''
}

const PageStub = defineComponent({
  name: 'PageStub',
  render: () => h('div', { class: 'page-stub' }, '内容区'),
})
let mounted: { app: VueApp; host: HTMLElement } | null = null

function setViewport(width: number): void {
  Object.defineProperty(window, 'innerWidth', { value: width, configurable: true })
  window.dispatchEvent(new Event('resize'))
}

async function mountShell(path = '/workbench/today'): Promise<{ host: HTMLElement }> {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: PageStub, meta: { title: '测试页' } }],
  })
  await router.push(path)
  await router.isReady()
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(AppShell)
  app.use(createPinia())
  app.use(router)
  app.mount(host)
  await nextTick()
  mounted = { app, host }
  return { host }
}

afterEach(() => {
  mounted?.app.unmount()
  mounted?.host.remove()
  mounted = null
  setViewport(1024)
  localStorage.clear()
  document.documentElement.removeAttribute('data-theme')
})

describe('AppShell 移动端 Reflow 抽屉态（R469）', () => {
  it('挂载行为：移动端开关切 drawer-open，桌面端切 collapsed', async () => {
    setViewport(320)
    const { host } = await mountShell()
    const root = (): HTMLElement => host.querySelector('.app-shell') as HTMLElement
    expect(root().classList.contains('mobile'), '320px 未判成移动端').toBe(true)
    expect(root().classList.contains('drawer-open'), '抽屉默认应是关的').toBe(false)

    const toggle = host.querySelector('[aria-label="切换侧边栏"]') as HTMLElement
    expect(toggle, '缺侧栏开关').not.toBeNull()
    toggle.click()
    await nextTick()
    expect(root().classList.contains('drawer-open'), '移动端点击没打开抽屉').toBe(true)
    toggle.click()
    await nextTick()
    expect(root().classList.contains('drawer-open'), '移动端再点没关闭抽屉').toBe(false)

    setViewport(1280)
    await nextTick()
    expect(root().classList.contains('mobile'), '1280px 仍判成移动端').toBe(false)
    toggle.click()
    await nextTick()
    expect(root().classList.contains('collapsed'), '桌面端点击没切折叠态').toBe(true)
    expect(root().classList.contains('drawer-open'), '桌面端不该走抽屉').toBe(false)
  })

  // 以下三条保留源码判据：媒体查询/transform/margin 是 CSS，jsdom 无布局引擎不可观测
  // （t760 审计结论：留给浏览器 spec）。
  it('移动端侧栏基线 translateX(-100%) 隐藏，仅 drawer-open 态滑出（保留：CSS 不可观测）', () => {
    const media = mediaBlock(source)
    expect(media, '基线必须 translateX(-100%) 隐藏').toMatch(/\.sidebar\s*\{[^}]*transform:\s*translateX\(-100%\)/)
    expect(media, '只有 drawer-open 态才滑出').toMatch(
      /\.app-shell\.mobile\.drawer-open\s+\.sidebar\s*\{[^}]*transform:\s*translateX\(0\)/,
    )
    expect(media, '禁止无条件的 .app-shell.mobile .sidebar 常驻').not.toMatch(
      /\.app-shell\.mobile\s+\.sidebar\s*\{[^}]*transform:\s*translateX\(0\)/,
    )
  })

  it('移动端 topbar/content margin-left 归零，不再有侧栏偏移补偿（保留：CSS）', () => {
    const media = mediaBlock(source)
    expect(media, '移动端 topbar/content 必须 margin-left:0').toMatch(/\.topbar,\s*\.content\s*\{[^}]*margin-left:\s*0/)
    expect(media, '移动端禁止 --sidebar-width 偏移').not.toMatch(
      /\.topbar,\s*\.content\s*\{[^}]*margin-left:\s*var\(--sidebar-width\)/,
    )
  })

  it('R293 过时移动端偏移补偿已移除（保留：CSS）', () => {
    expect(source, '不得再保留移动端 topbar/content 的 --sidebar-width 补偿').not.toMatch(
      /@media\s*\(\s*max-width:\s*768px\s*\)\s*\{[\s\S]*?\.topbar,\s*\.content\s*\{[^}]*margin-left:\s*var\(--sidebar-width\)/,
    )
  })
})
