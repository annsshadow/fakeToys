// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R301 EndpointFold 端点折叠容器契约（t741：源码文本断言 → 真挂载行为断言）。
 *
 * 原文件 12 条 `toContain(tpl, '…')` 全部断言在 EndpointFold.vue 源码上；
 * 该组件只依赖 vue（props + slots），可以真挂载断言 DOM：
 *  - 默认折叠 = aria-expanded=false 且面板 v-show 隐藏；
 *  - defaultOpen=true 初始展开；
 *  - 点击开关切换；
 *  - groups 存在时按组渲染具名插槽，否则渲染默认插槽；
 *  - v-show（而不是 v-if）：折叠时插槽内容仍在 DOM 里（不销毁按钮）。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick } from 'vue'
import { describe, expect, it } from 'vitest'

import EndpointFold from '../components/admin/EndpointFold.vue'

async function mount(props: Record<string, unknown>, slots: Record<string, any> = {}) {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp({ render: () => h(EndpointFold, props, slots) })
  app.mount(host)
  for (let i = 0; i < 10; i++) await nextTick()
  return { host, app }
}

const toggle = (host: HTMLElement) =>
  host.querySelector('[data-testid="endpoint-fold-toggle"]') as HTMLButtonElement | null
const panel = (host: HTMLElement) =>
  host.querySelector('[data-testid="endpoint-fold-panel"]') as HTMLElement | null

describe('R301 EndpointFold 端点折叠容器（真挂载）', () => {
  it('默认折叠：aria-expanded=false 且面板 display:none；点击后展开', async () => {
    const { host, app } = await mount({ devToolsEnabled: true, totalCount: 3 })
    expect(toggle(host)?.getAttribute('aria-expanded')).toBe('false')
    expect(panel(host)?.style.display).toBe('none')

    toggle(host)!.click()
    await nextTick()
    expect(toggle(host)?.getAttribute('aria-expanded')).toBe('true')
    expect(panel(host)?.style.display).not.toBe('none')

    app.unmount()
    host.remove()
  })

  it('defaultOpen=true 时初始展开', async () => {
    const { host, app } = await mount({ devToolsEnabled: true, defaultOpen: true })
    expect(toggle(host)?.getAttribute('aria-expanded')).toBe('true')
    expect(panel(host)?.style.display).not.toBe('none')
    app.unmount()
    host.remove()
  })

  it('groups 存在时按组渲染具名插槽（group-<key>）', async () => {
    const { host, app } = await mount(
      { devToolsEnabled: true, groups: [{ key: 'read', label: '读操作' }], totalCount: 1 },
      { 'group-read': () => h('button', 'READ-BTN') },
    )
    const text = host.textContent ?? ''
    expect(text).toContain('读操作')
    expect(text).toContain('READ-BTN')
    app.unmount()
    host.remove()
  })

  it('无 groups 时渲染默认插槽；折叠时插槽内容仍在 DOM（v-show 不销毁）', async () => {
    const { host, app } = await mount(
      { devToolsEnabled: true },
      { default: () => h('span', 'DEFAULT-SLOT') },
    )
    // 面板默认隐藏，但插槽节点仍存在 —— 这是 v-show 而不是 v-if 的行为判据。
    expect(panel(host)?.style.display).toBe('none')
    expect(host.textContent ?? '').toContain('DEFAULT-SLOT')
    app.unmount()
    host.remove()
  })

  it('devToolsEnabled=false 时整块不渲染', async () => {
    const { host, app } = await mount(
      { devToolsEnabled: false },
      { default: () => h('span', 'DEFAULT-SLOT') },
    )
    expect(host.querySelector('.endpoint-fold')).toBeNull()
    app.unmount()
    host.remove()
  })
})
