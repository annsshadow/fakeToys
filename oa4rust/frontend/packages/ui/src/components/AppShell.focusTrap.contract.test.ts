// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R301 t12 框架层实质升级：命令面板声明 aria-modal="true"，必须真正把键盘焦点
 * 限制在面板内并在关闭后归还触发者，否则读屏/键盘用户会 Tab 到被遮挡的背景页。
 * 契约直接执行 focus trap 工具在 jsdom DOM 上验证行为，而不是只做源码正则断言。
 *
 * t859：最后一条 AppShell 集成用例原先对 AppShell.vue 做 9 处源码字符串断言；
 * 已改为真挂载（真 router + pinia）后的 DOM/键盘行为断言。import/ref/install/
 * release/onUnmounted 这些接线不再单独断言，而由「Tab 被限制」「Escape 归还焦点」
 * 「卸载后不再拦截」三条行为覆盖；role/aria-modal/tabindex/data-oa-global-search
 * 直接读 DOM 属性。
 */
// @vitest-environment jsdom
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent, h, nextTick, type App as VueApp } from 'vue'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'

import AppShell from './AppShell.vue'

type TrapHandle = { update(): void; release(): void }

const PageStub = defineComponent({
  name: 'PageStub',
  render: () => h('div', { class: 'page-stub' }, '内容区'),
})

let mounted: { app: VueApp; host: HTMLElement; router: Router } | null = null

function fixture() {
  document.body.innerHTML = `
    <button id="outside-before">背景按钮</button>
    <button id="trigger" data-testid="command-palette-trigger">打开</button>
    <div id="backdrop">
      <section role="dialog" aria-modal="true" data-testid="command-palette">
        <input data-oa-command-search aria-label="命令面板搜索" />
        <button class="command-item" type="button">页面一</button>
        <button class="command-item" type="button">页面二</button>
      </section>
    </div>
    <button id="outside-after">背景按钮二</button>
  `
  return {
    dialog: document.querySelector('#backdrop') as HTMLElement,
    input: document.querySelector('[data-oa-command-search]') as HTMLInputElement,
    first: document.querySelector('.command-item') as HTMLButtonElement,
    last: document.querySelectorAll('.command-item')[1] as HTMLButtonElement,
    trigger: document.querySelector('#trigger') as HTMLButtonElement,
    before: document.querySelector('#outside-before') as HTMLButtonElement,
    after: document.querySelector('#outside-after') as HTMLButtonElement,
  }
}

function pressTab(target: Element, shift = false) {
  const evt = new KeyboardEvent('keydown', { key: 'Tab', shiftKey: shift, bubbles: true, cancelable: true })
  target.ownerDocument.dispatchEvent(evt)
  return evt
}

async function loadTrap() {
  const mod = await import('./focusTrap')
  return mod.installFocusTrap
}

async function mountShell(): Promise<HTMLElement> {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: PageStub, meta: { title: '测试页' } }],
  })
  await router.push('/workbench/today')
  await router.isReady()
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(AppShell)
  app.use(createPinia())
  app.use(router)
  app.mount(host)
  await nextTick()
  mounted = { app, host, router }
  return host
}

async function openPalette(host: HTMLElement): Promise<HTMLButtonElement> {
  const trigger = host.querySelector('[data-testid="command-palette-trigger"]') as HTMLButtonElement
  trigger.focus()
  trigger.click()
  await nextTick()
  await nextTick()
  return trigger
}

afterEach(() => {
  if (mounted) {
    mounted.app.unmount()
    mounted.host.remove()
    mounted = null
  }
  document.body.innerHTML = ''
  localStorage.clear()
  document.documentElement.removeAttribute('data-theme')
})

describe('R301 t12 命令面板焦点陷阱契约', () => {
  it('导出 installFocusTrap 工具并在挂载时把焦点移入面板', async () => {
    const installFocusTrap = await loadTrap()
    expect(typeof installFocusTrap).toBe('function')
    const f = fixture()
    const handle: TrapHandle = installFocusTrap(f.dialog)
    expect(document.activeElement).toBe(f.input)
    handle.release()
  })

  it('Tab 在面板内循环，不逃逸到背景按钮', async () => {
    const installFocusTrap = await loadTrap()
    const f = fixture()
    const handle: TrapHandle = installFocusTrap(f.dialog)
    f.last.focus()
    const evt = pressTab(f.last)
    expect(evt.defaultPrevented).toBe(true)
    expect(document.activeElement).toBe(f.input)
    handle.release()
  })

  it('Shift+Tab 反向循环，不逃逸到背景按钮', async () => {
    const installFocusTrap = await loadTrap()
    const f = fixture()
    const handle: TrapHandle = installFocusTrap(f.dialog)
    f.input.focus()
    const evt = pressTab(f.input, true)
    expect(evt.defaultPrevented).toBe(true)
    expect(document.activeElement).toBe(f.last)
    handle.release()
  })

  it('release 后焦点归还触发者，并移除键盘监听', async () => {
    const installFocusTrap = await loadTrap()
    const f = fixture()
    f.trigger.focus()
    const handle: TrapHandle = installFocusTrap(f.dialog, f.trigger)
    handle.release()
    expect(document.activeElement).toBe(f.trigger)
    const before = document.activeElement
    f.input.focus()
    pressTab(f.input)
    expect(document.activeElement).not.toBe(before)
  })

  it('空面板也能用 tabindex=-1 接住焦点，不逃逸背景', async () => {
    const installFocusTrap = await loadTrap()
    document.body.innerHTML = '<button id="bg">背景</button><section id="empty-dialog"></section>'
    const empty = document.querySelector('#empty-dialog') as HTMLElement
    const handle: TrapHandle = installFocusTrap(empty)
    expect(document.activeElement).toBe(empty)
    handle.release()
  })

  it('真挂载 AppShell：面板声明 dialog 语义，Tab/Shift+Tab 在面板内循环，Escape 关闭并归还焦点', async () => {
    const host = await mountShell()
    const trigger = await openPalette(host)
    const dialog = host.querySelector('[data-testid="command-palette"]') as HTMLElement
    expect(dialog, '命令面板应已渲染').not.toBeNull()
    expect(dialog.getAttribute('role')).toBe('dialog')
    expect(dialog.getAttribute('aria-modal')).toBe('true')
    expect(dialog.getAttribute('tabindex')).toBe('-1')

    const search = host.querySelector('[data-oa-command-search]') as HTMLInputElement
    expect(search, '面板内应有搜索框').not.toBeNull()
    expect(document.activeElement, '打开后焦点应移入面板').toBe(search)

    const items = host.querySelectorAll('.command-item')
    expect(items.length).toBeGreaterThan(0)
    const last = items[items.length - 1] as HTMLElement
    last.focus()
    const tab = pressTab(last)
    expect(tab.defaultPrevented, '最后一项 Tab 应被拦截').toBe(true)
    expect(document.activeElement).toBe(search)

    search.focus()
    const shiftTab = pressTab(search, true)
    expect(shiftTab.defaultPrevented, '首项 Shift+Tab 应被拦截').toBe(true)
    expect(document.activeElement).toBe(last)

    search.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
    await nextTick()
    expect(host.querySelector('[data-testid="command-palette"]'), 'Escape 后面板应关闭').toBeNull()
    expect(document.activeElement, '关闭后焦点应归还触发者').toBe(trigger)
  })

  it('顶栏搜索框带 data-oa-global-search，Ctrl+K 可打开面板', async () => {
    const host = await mountShell()
    const search = host.querySelector('[data-oa-global-search]') as HTMLInputElement
    expect(search, '顶栏应有全局搜索框').not.toBeNull()
    search.focus()
    search.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true }))
    await nextTick()
    await nextTick()
    expect(host.querySelector('[data-testid="command-palette"]')).not.toBeNull()
  })

  it('卸载 AppShell 时释放焦点陷阱，之后的 Tab 不再被拦截', async () => {
    const host = await mountShell()
    await openPalette(host)
    expect(host.querySelector('[data-testid="command-palette"]')).not.toBeNull()
    mounted!.app.unmount()
    mounted = null
    const tab = pressTab(document.body)
    expect(tab.defaultPrevented).toBe(false)
  })
})
