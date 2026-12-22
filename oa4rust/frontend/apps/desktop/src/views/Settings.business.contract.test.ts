// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Settings 业务视图契约（行为版，t797）。
 *
 * 原文件对 Settings.vue 的 template 做源码文本断言（5 组 toContain/toMatch），
 * 能被注释/字符串/无关代码满足却测不到真实渲染。本版真挂载 Settings，
 * mock @oa4rust/sdk 传输层与 toast，断言真实 DOM 结构：
 *  - 分组导航 + 基础/安全/通知/关于四个面板；
 *  - tabsections 可切换（role/aria-selected/active）；
 *  - 基础/安全用真实表单控件（form/select/number/submit）；
 *  - 通知用复选框，四个面板业务 class 齐备；
 *  - 无端点调试按钮、副标题不暴露 API 路径。
 * 断言判据只有 DOM，不对源码文本做匹配。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  gets: [] as string[],
  posts: [] as Array<{ path: string; body: any }>,
  toast: { success: [] as string[], error: [] as string[] },
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.gets.push(path)
      return Promise.resolve({ data: [] })
    },
    post: (path: string, body?: unknown) => {
      H.posts.push({ path, body })
      return Promise.resolve({})
    },
  },
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (m: string) => H.toast.success.push(String(m)),
    error: (m: string) => H.toast.error.push(String(m)),
  },
}))

async function flush(): Promise<void> {
  for (let i = 0; i < 3; i++) {
    await nextTick()
    await new Promise((r) => setTimeout(r, 0))
  }
}

async function mount(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: Settings } = await import('./Settings.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(Settings)
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

function tab(host: HTMLElement, label: string): HTMLElement {
  const el = Array.from(host.querySelectorAll('.s-item')).find((n) => n.textContent?.includes(label))
  if (!el) throw new Error('未找到分组: ' + label)
  return el as HTMLElement
}

beforeEach(() => {
  H.gets.length = 0
  H.posts.length = 0
  H.toast.success.length = 0
  H.toast.error.length = 0
  document.body.innerHTML = ''
})

describe('Settings 业务视图契约（行为）', () => {
  it('①默认视图提供分组导航与四个面板', async () => {
    const { host, unmount } = await mount()
    const text = host.textContent ?? ''
    expect(text).toContain('系统设置')
    expect(text).toContain('设置分组')
    expect(host.querySelector('[data-testid="settings-sidebar"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="settings-main"]')).not.toBeNull()
    for (const label of ['基础配置', '安全设置', '通知配置', '关于']) {
      expect(tab(host, label), `缺少分组: ${label}`).toBeTruthy()
    }
    expect(host.querySelector('.basic-panel h2')?.textContent).toBe('基础配置')
    unmount()
  })

  it('②分组导航渲染为可切换 tab', async () => {
    const { host, unmount } = await mount()
    expect(host.querySelector('[role="tablist"]')).not.toBeNull()
    const tabs = host.querySelectorAll('[role="tab"]')
    expect(tabs.length).toBe(4)
    expect(tabs[0].getAttribute('aria-selected')).toBe('true')

    const security = tab(host, '安全设置')
    security.click()
    await flush()
    expect(security.getAttribute('aria-selected')).toBe('true')
    expect(security.classList.contains('active')).toBe(true)
    expect(host.querySelector('.security-panel')).not.toBeNull()
    expect(host.querySelector('.basic-panel')).toBeNull()
    unmount()
  })

  it('③基础与安全面板用真实表单控件', async () => {
    const { host, unmount } = await mount()
    expect(host.querySelector('.basic-panel form')).not.toBeNull()
    expect(host.querySelector('.basic-panel select')).not.toBeNull()
    expect(host.querySelector('.basic-panel button[type="submit"]')).not.toBeNull()

    tab(host, '安全设置').click()
    await flush()
    expect(host.querySelector('.security-panel input[type="number"]')).not.toBeNull()
    expect(host.querySelector('.security-panel button[type="submit"]')).not.toBeNull()
    unmount()
  })

  it('④通知面板用复选框开关，四个面板业务 class 齐备', async () => {
    const { host, unmount } = await mount()
    expect(host.querySelector('.basic-panel')).not.toBeNull()
    tab(host, '安全设置').click()
    await flush()
    expect(host.querySelector('.security-panel')).not.toBeNull()
    tab(host, '通知配置').click()
    await flush()
    expect(host.querySelector('.notify-panel input[type="checkbox"]')).not.toBeNull()
    tab(host, '关于').click()
    await flush()
    expect(host.querySelector('.about-panel')).not.toBeNull()
    unmount()
  })

  it('⑤无端点调试按钮，副标题不暴露 API 路径', async () => {
    const { host, unmount } = await mount()
    const subtitle = host.querySelector('.view-header .subtitle')?.textContent ?? ''
    expect(subtitle).not.toContain('/api/')
    expect(host.textContent).not.toContain('/api/')
    const before = H.gets.length
    for (const btn of Array.from(host.querySelectorAll('button'))) {
      expect(btn.textContent).not.toMatch(/调试|刷新配置|重新加载/)
      btn.click()
      await flush()
    }
    expect(H.gets).toHaveLength(before)
    unmount()
  })
})
