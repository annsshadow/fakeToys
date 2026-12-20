// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 导航完整性：真挂载 AppShell（jsdom + 真 vue-router + 真 pcPrimaryNav 数据）。
 * 只保留两类不可行为化的源码断言，理由写在各 it 内：
 *  - main.ts 导入即启动整个应用，jsdom 不能 import，只能读源码核对注册表；
 *  - 遗留标识符是死代码，渲染层不可观察。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent, h, nextTick, type App as VueApp } from 'vue'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'
import AppShell from './AppShell.vue'
import * as navData from './pcPrimaryNav'
import { PC_DOMAINS, pcPrimaryNavGroups } from './pcPrimaryNav'

const mainTs = readFileSync(resolve(import.meta.dirname, '../../../../apps/desktop/src/main.ts'), 'utf8')
const shellSource = readFileSync(resolve(import.meta.dirname, 'AppShell.vue'), 'utf8')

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

async function flush(): Promise<void> {
  await nextTick()
  await new Promise((done) => setTimeout(done, 0))
}

/** main.ts 的路由注册表；容忍 `path : "..."` 这类空白/引号变化。 */
function registeredPaths(): Set<string> {
  const out = new Set<string>()
  for (const m of mainTs.matchAll(/path:\s*['"]([^'"]*)['"]/g)) {
    const p = m[1]
    if (p.startsWith('/') || p === '') out.add(p)
    else if (!p.includes(':')) out.add('/' + p)
  }
  return out
}

afterEach(() => {
  mounted?.app.unmount()
  mounted?.host.remove()
  mounted = null
  localStorage.clear()
  document.documentElement.removeAttribute('data-theme')
})

describe('AppShell 唯一权威六域 IA 与路由完整性', () => {
  it('导航项可键盘进入：对非当前项按 Enter 会跳到它的路由', async () => {
    // 六域顺序/aria-label/数据源由 AppShell.aiShell.behavior.test.ts 的「TF-NAV-1 DOM 版」覆盖，
    // aria-current 由 AppShell.navLandmarkA11y 覆盖；`v-for` 与 `from './pcPrimaryNav'` 的接线
    // 由这些 DOM 用例证明（渲染内容必须来自该数据源），因此原源码断言删除。
    const { host, router } = await mountShell()
    const target = pcPrimaryNavGroups[1].items[0]
    const item = [...host.querySelectorAll<HTMLElement>('.sidebar-nav .nav-item')].find(
      (el) => el.textContent?.includes(target.label),
    )
    expect(item, `未渲染导航项 ${target.label}`).toBeDefined()
    item!.focus()
    item!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    await flush()
    expect(router.currentRoute.value.path).toBe(target.path)
  })

  it('旧版视图、设计器中心与双导航模型已删除，渲染层没有旧入口', async () => {
    const { host } = await mountShell()
    const text = host.textContent ?? ''
    for (const label of ['（旧版）', '旧版入口', '业务页直达', '设计器中心']) {
      expect(text, `旧入口仍渲染: ${label}`).not.toContain(label)
    }
    // 可 import 的数据用真实断言；main.ts 不可 import（导入即挂载应用）。
    expect(PC_DOMAINS).not.toContain('设计器中心')
    expect('STUDIO_SUBPAGES' in navData).toBe(false)
    // 遗留变量/常量名是死代码，DOM 不可观察；main.ts 同理只能读源码。
    for (const token of ['studioVisible', 'studioNav', 'legacyNavItems', 'legacyAdminItems', 'LEGACY_ADMIN_PATHS', 'navGroups', 'adminGroup', 'adminNavGroups']) {
      expect(shellSource, token).not.toContain(token)
    }
    expect(mainTs).not.toContain('AdminLayout')
  })

  it('全部导航项都在 main.ts 注册，无死链', () => {
    // main.ts 导入即启动整个应用，jsdom 不能 import；这里只对照源码注册表。
    const registered = registeredPaths()
    const navPaths = [...new Set(pcPrimaryNavGroups.flatMap((group) => group.items.map((item) => item.path)))]
    const missing = navPaths.filter((p) => !registered.has(p))
    expect(missing, `无对应注册路由的导航项: ${missing.join(', ')}`).toEqual([])
  })

  it('命令面板具备 dialog/listbox/option 语义（真挂载）', async () => {
    // installFocusTrap 的源码断言删除：焦点循环/归还已由 AppShell.focusTrap 行为测试覆盖。
    const { host } = await mountShell()
    const search = host.querySelector('[data-oa-global-search]') as HTMLInputElement
    search.focus()
    search.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true }))
    await nextTick()
    const dialog = host.querySelector('[role="dialog"]')
    expect(dialog, '命令面板未打开').not.toBeNull()
    expect(dialog!.getAttribute('aria-modal')).toBe('true')
    expect(host.querySelector('[role="listbox"]')).not.toBeNull()
    expect(host.querySelector('[role="listbox"] [role="option"]')).not.toBeNull()
  })

  it('移动端底部导航只含业务页，且每条路径都在 main.ts 注册', async () => {
    const { host, router } = await mountShell('/workbench/today', 375)
    const tabs = [...host.querySelectorAll<HTMLElement>('.tab-bar .tab-item')]
    expect(tabs.length, '移动端底部导航未渲染').toBe(4)
    const visited: string[] = []
    for (const tab of tabs) {
      tab.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await flush()
      visited.push(router.currentRoute.value.path)
    }
    expect(visited).toEqual(['/workbench/today', '/approval/todo', '/content/files', '/personal'])
    const registered = registeredPaths()
    for (const p of visited) expect(registered.has(p), `${p} 未注册`).toBe(true)
  })
})
