// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R223 契约：导航 landmark 可区分 + 当前位置语义（WCAG 1.3.1 / 2.4.8）。
 *
 * t1019：原文件是 readFileSync 源码文本断言，现改为真挂载 AppShell 的 DOM 断言：
 *  - 两处 <nav>（侧栏、移动端底部 Tab）的 aria-label 真实存在于渲染结果且互不相同；
 *  - 导航项用 isActive(...) 派生 aria-current="page"：每处导航恰好一个当前项，其余项无该属性。
 * 移动端底部 Tab 需要 isMobile 视口，挂载前设置 window.innerWidth。
 */
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent, h, nextTick, type App as VueApp } from 'vue'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'
import AppShell from './AppShell.vue'

const PageStub = defineComponent({
  name: 'PageStub',
  render: () => h('div', { class: 'page-stub' }, '内容区'),
})

let mounted: { app: VueApp; host: HTMLElement } | null = null

async function mountShell(path = '/workbench/today', width = 1280): Promise<{ host: HTMLElement; router: Router }> {
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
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
  return { host, router }
}

afterEach(() => {
  mounted?.app.unmount()
  mounted?.host.remove()
  mounted = null
  localStorage.clear()
  document.documentElement.removeAttribute('data-theme')
})

describe('导航 landmark 与当前位置语义（WCAG 1.3.1 / 2.4.8，真挂载）', () => {
  it('移动端底部导航 <nav> 带可区分的 aria-label；桌面宽度下不渲染', async () => {
    const mobile = await mountShell('/workbench/today', 375)
    const sidebar = mobile.host.querySelector('nav.sidebar-nav')
    const tabbar = mobile.host.querySelector('nav.tab-bar')
    expect(sidebar, '侧栏 nav 未渲染').not.toBeNull()
    expect(tabbar, '移动端底部 Tab 未渲染').not.toBeNull()
    expect(tabbar!.getAttribute('aria-label'), '底部 Tab 导航缺少 aria-label').toBeTruthy()
    expect(sidebar!.getAttribute('aria-label'), '侧栏导航缺少 aria-label').toBeTruthy()
    expect(tabbar!.getAttribute('aria-label'), '两处导航 aria-label 不得相同').not.toBe(
      sidebar!.getAttribute('aria-label'),
    )

    const desktop = await mountShell('/workbench/today', 1280)
    expect(desktop.host.querySelector('nav.tab-bar'), '桌面宽度不应渲染底部 Tab').toBeNull()
  })

  it('两处导航的 aria-current 只落在当前项：每处恰好一个 page，其余项无该属性', async () => {
    const { host } = await mountShell('/approval/todo', 375)
    for (const selector of ['nav.sidebar-nav', 'nav.tab-bar']) {
      const nav = host.querySelector(selector)
      expect(nav, `${selector} 未渲染`).not.toBeNull()
      const items = [...nav!.querySelectorAll<HTMLElement>('[role="button"]')]
      expect(items.length, `${selector} 导航项为空`).toBeGreaterThan(0)
      const current = items.filter((el) => el.getAttribute('aria-current') === 'page')
      expect(current.length, `${selector} 当前项数量`).toBe(1)
      expect(
        items.filter((el) => el.hasAttribute('aria-current') && el.getAttribute('aria-current') !== 'page'),
        `${selector} 非当前项不得产生 current 语义`,
      ).toHaveLength(0)
    }
  })
})
