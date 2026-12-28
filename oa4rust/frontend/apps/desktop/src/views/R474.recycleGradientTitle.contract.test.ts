// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R474 RecycleApp 标题渐变渲染契约：
 * .view-header h1 规则块不得用实心 color 覆盖 .ai-gradient-text 的
 * color: transparent，否则渐变背景被遮蔽。真父版必 RED、修复版必 GREEN。
 *
 * t721：模板锚点那一条改为**真挂载 RecycleApp 的 DOM 断言**；四条 CSS 规则块断言
 * 保留为源码判据并写明理由（jsdom 不注入 SFC 的 <style>，计算样式不可观测）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick } from 'vue'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({ calls: [] as Array<{ verb: string; path: string }> }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      if (path.startsWith('/recycle/list')) {
        return Promise.resolve({ type: 'success', data: [] })
      }
      return Promise.resolve({ type: 'success', data: { data: [], count: 0 } })
    },
    post: (path: string) => {
      H.calls.push({ verb: 'post', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
    put: (path: string) => {
      H.calls.push({ verb: 'put', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
    delete: (path: string) => {
      H.calls.push({ verb: 'delete', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
  },
  ApiError: class ApiError extends Error {},
  extractErrorMessage: () => '',
  useSession: () => ({ state: { user: null } }),
}))
vi.mock('../utils/toast', () => ({
  confirmMsg: vi.fn(async () => true),
  toast: { error: vi.fn(), success: vi.fn(), info: vi.fn() },
}))

const source = readFileSync(resolve(import.meta.dirname, 'RecycleApp.vue'), 'utf8')

/** 精确取选择器规则体（源码选择器后直接跟 {） */
function ruleBody(src: string, selector: string): string {
  const at = src.indexOf(`${selector}{`)
  if (at < 0) return ''
  const open = src.indexOf('{', at)
  const close = src.indexOf('}', open)
  if (open < 0 || close < 0) return ''
  return src.slice(open + 1, close)
}

async function settle(rounds = 60): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountView(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: View } = await import('./RecycleApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.use(VueQueryPlugin, { queryClient: new QueryClient({ defaultOptions: { queries: { retry: false } } }) })
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  await settle()
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

describe('R474 RecycleApp 页标题渐变渲染契约', () => {
  const titleBody = ruleBody(source, '.view-header h1')
  const gradientBody = ruleBody(source, '.o2-brand')

  beforeEach(() => {
    H.calls.length = 0
    document.body.innerHTML = ''
  })

  it('标题 h1 真渲染：带 o2-brand 类、文案「回收站」、两个 testid 都在', async () => {
    const { host, unmount } = await mountView()
    try {
      const title = host.querySelector('h1') as HTMLElement | null
      expect(title, '标题没渲染').not.toBeNull()
      expect(title?.classList.contains('o2-brand'), '标题丢了 o2-brand（渐变类）').toBe(true)
      expect(title?.textContent?.trim()).toBe('回收站')
      expect(host.querySelector('[data-testid="recycle-business-view"]')).not.toBeNull()
      expect(host.querySelector('[data-testid="recycle-header"]')).not.toBeNull()
    } finally {
      unmount()
    }
  })

  // 以下四条保留源码判据：CSS 规则块在 jsdom 里不可观测（SFC <style> 不注入、
  // getComputedStyle 拿不到 scoped 样式），行为层没有可断言的对象。
  it('.view-header h1 不得用实心 color 覆盖渐变 transparent（核心缺陷断言，保留：CSS 不可观测）', () => {
    expect(titleBody, '必须保留 .view-header h1 规则块').not.toBe('')
    expect(titleBody, '不得再有 color:var(--color-primary) 遮蔽渐变').not.toMatch(/color:\s*var\(--color-primary\)/)
  })

  it('渐变声明块保留 background 与 background-clip:text（保留：CSS 不可观测）', () => {
    expect(gradientBody, '必须保留 .o2-brand 规则块').not.toBe('')
    expect(gradientBody).toMatch(/background:\s*var\(--brand\)/)
    expect(gradientBody).toMatch(/background-clip:\s*text/)
    expect(gradientBody).toMatch(/color:\s*transparent/)
  })

  it('标题字体字号、间距与 text-shadow 零改（保留：CSS 不可观测）', () => {
    expect(titleBody).toContain('font-family')
    expect(titleBody).toMatch(/font-size:\s*20px/)
    expect(titleBody).toMatch(/margin:\s*0 0 4px/)
    expect(titleBody).toMatch(/text-shadow:\s*0 0 15px var\(--brand-soft\)/)
  })

  it('按钮样式零改：品牌渐变与原色值/危险色声明保留（保留：CSS 不可观测）', () => {
    const btnBrand = ruleBody(source, '.btn-primary')
    expect(btnBrand).toMatch(/background:\s*var\(--brand\)/)
    expect(source).toContain('.btn-primary{padding:8px 20px;background:var(--brand)')
    expect(source).toContain('.btn-danger{padding:8px 20px;background:var(--color-error)')
  })
})
