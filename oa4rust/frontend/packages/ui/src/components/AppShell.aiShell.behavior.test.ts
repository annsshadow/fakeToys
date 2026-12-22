// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R300 B1 AI 应用外壳行为测试：真挂载 AppShell（jsdom + 真 vue-router + 真 SDK 单例），
 * 用键盘/点击驱动后断言 DOM。仅剩的源码断言（CSS 令牌）在
 * AppShell.aiShell.contract.test.ts 保留并逐条说明理由。
 */
// @vitest-environment jsdom
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createApp, defineComponent, h, nextTick, type App as VueApp } from 'vue'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'
import AppShell from './AppShell.vue'

const PageStub = defineComponent({
  name: 'PageStub',
  render: () => h('div', { class: 'page-stub' }, '内容区'),
})

let mounted: { app: VueApp; host: HTMLElement } | null = null

async function mountShell(path = '/workbench/today'): Promise<{ host: HTMLElement; router: Router }> {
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

function pressKey(target: Element, key: string, init: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init })
  target.dispatchEvent(event)
  return event
}

afterEach(() => {
  mounted?.app.unmount()
  mounted?.host.remove()
  mounted = null
  localStorage.clear()
  document.documentElement.removeAttribute('data-theme')
})

describe('R300 B1 PC AI 应用外壳行为', () => {
  it('顶栏真实渲染多段面包屑、活动页签条与命令面板入口', async () => {
    const { host } = await mountShell('/workbench/today')
    const breadcrumb = host.querySelector('nav[aria-label="面包屑"]')
    expect(breadcrumb).not.toBeNull()
    expect(breadcrumb!.querySelector('.breadcrumb-trail')).not.toBeNull()
    expect(breadcrumb!.textContent).toContain('我的工作台')
    expect(breadcrumb!.textContent).toContain('测试页')
    expect(breadcrumb!.querySelector('.breadcrumb-current')?.getAttribute('aria-current')).toBe('page')
    expect(host.querySelector('nav[aria-label="已打开的页签"][data-testid="workspace-tabs"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="command-palette-trigger"]')).not.toBeNull()
  })

  it('Ctrl+K 与 meta+K 都能打开命令面板，Escape 关闭并把焦点归还触发者', async () => {
    const { host } = await mountShell()
    const search = host.querySelector('[data-oa-global-search]') as HTMLInputElement
    search.focus()

    pressKey(search, 'k', { ctrlKey: true })
    await nextTick()
    let dialog = host.querySelector('[data-testid="command-palette"]') as HTMLElement | null
    expect(dialog).not.toBeNull()
    expect(dialog!.getAttribute('role')).toBe('dialog')
    expect(dialog!.getAttribute('aria-modal')).toBe('true')

    pressKey(dialog!, 'Escape')
    await nextTick()
    expect(host.querySelector('[data-testid="command-palette"]')).toBeNull()
    expect(document.activeElement).toBe(search)

    pressKey(search, 'k', { metaKey: true })
    await nextTick()
    dialog = host.querySelector('[data-testid="command-palette"]') as HTMLElement | null
    expect(dialog).not.toBeNull()
  })

  it('方向键移动选中项，Enter 打开选中的页面', async () => {
    const { host, router } = await mountShell()
    const push = vi.spyOn(router, 'push')
    ;(host.querySelector('[data-testid="command-palette-trigger"]') as HTMLElement).click()
    await nextTick()

    const dialog = host.querySelector('[data-testid="command-palette"]') as HTMLElement
    const items = Array.from(host.querySelectorAll('.command-item'))
    expect(items.length).toBeGreaterThan(1)
    expect(items[0].classList.contains('active')).toBe(true)

    pressKey(dialog, 'ArrowDown')
    await nextTick()
    expect(items[1].classList.contains('active')).toBe(true)
    expect(items[0].classList.contains('active')).toBe(false)

    pressKey(dialog, 'ArrowUp')
    await nextTick()
    expect(items[0].classList.contains('active')).toBe(true)

    pressKey(dialog, 'Enter')
    await nextTick()
    expect(push).toHaveBeenCalledWith('/workbench/today')
  })

  it('全局搜索回车跳转到全局搜索页并携带去空白后的关键字', async () => {
    const { host, router } = await mountShell()
    const push = vi.spyOn(router, 'push')
    const search = host.querySelector('[data-oa-global-search]') as HTMLInputElement
    search.value = '  合同审批  '
    search.dispatchEvent(new Event('input'))
    await nextTick()

    pressKey(search, 'Enter')
    await nextTick()
    expect(push).toHaveBeenCalledWith({ path: '/content/search', query: { q: '合同审批' } })
  })

  it('主题切换按钮具名，点击后真实切换文档主题并更新文案与图标', async () => {
    const { host } = await mountShell()
    const toggle = host.querySelector('.theme-toggle') as HTMLButtonElement
    expect(toggle.getAttribute('aria-label')).toBe('切换主题')
    const label = () => toggle.querySelector('.theme-toggle-label')!.textContent
    const iconPath = () => toggle.querySelector('path')!.getAttribute('d')

    const darkLabel = label()
    const darkIcon = iconPath()

    toggle.click()
    await nextTick()
    expect(document.documentElement.getAttribute('data-theme')).toBe('light')
    expect(label()).not.toBe(darkLabel)
    expect(iconPath()).not.toBe(darkIcon)
    expect(label()).toBe('深色模式')

    toggle.click()
    await nextTick()
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark')
    expect(label()).toBe(darkLabel)
    expect(iconPath()).toBe(darkIcon)
  })

  it('搜索入口带 data-oa-global-search 且可聚焦（R207 接线的 DOM 版）', async () => {
    const { host } = await mountShell('/workbench/today')
    const entry = host.querySelector('[data-oa-global-search]') as HTMLElement | null
    expect(entry, '搜索入口缺失').not.toBeNull()
    // 真实语义：可聚焦（不只是属性字符串）。
    entry!.focus()
    expect(document.activeElement).toBe(entry)
  })

  it('侧栏 nav 有可区分 aria-label，且当前项恰好一个 aria-current=page（R223 DOM 版）', async () => {
    const { host } = await mountShell('/workbench/today')
    const sidebar = host.querySelector('nav.sidebar-nav') as HTMLElement | null
    expect(sidebar, '侧栏 nav 缺失').not.toBeNull()
    expect(sidebar!.getAttribute('aria-label'), '侧栏 nav 要有 aria-label').toBeTruthy()
    const current = [...sidebar!.querySelectorAll('[aria-current="page"]')]
    expect(current.length, '侧栏当前项恰好一个').toBe(1)
    expect(current[0].textContent ?? '').toContain('今日')
  })

  it('侧栏 nav 的 aria-label=主导航 且六域按序出现（TF-NAV-1 DOM 版）', async () => {
    const { host } = await mountShell('/workbench/today')
    const nav = host.querySelector('nav.sidebar-nav') as HTMLElement | null
    expect(nav, '侧栏 nav 缺失').not.toBeNull()
    expect(nav!.getAttribute('aria-label')).toBe('主导航')
    const text = nav!.textContent ?? ''
    let last = -1
    for (const label of ['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理', '日志与审计']) {
      const at = text.indexOf(label)
      expect(at, '六域缺失或乱序：' + label).toBeGreaterThan(last)
      last = at
    }
  })

  it('交互控件键盘可达：logo/nav-item/user-menu/collapse-btn 可聚焦且有可访问名（R206 DOM 版）', async () => {
    const { host } = await mountShell('/workbench/today')
    const focusable = (el: Element): boolean =>
      ['BUTTON', 'A', 'INPUT', 'SELECT', 'TEXTAREA'].includes(el.tagName) ||
      Number(el.getAttribute('tabindex') ?? '-1') >= 0
    const accessibleName = (el: Element): string =>
      (el.getAttribute('aria-label') ?? el.getAttribute('title') ?? el.textContent ?? '').trim()
    for (const selector of ['.logo', '.nav-item', '.user-menu', '.collapse-btn']) {
      const el = host.querySelector(selector)
      expect(el, '缺少控件 ' + selector).not.toBeNull()
      expect(focusable(el!), selector + ' 不可聚焦').toBe(true)
      expect(accessibleName(el!), selector + ' 无可访问名').not.toBe('')
    }
  })
})
