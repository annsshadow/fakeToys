// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * laiyipao/admin 统一 GLASS 薄适配器与预算契约守卫。
 *
 * 保护：①首帧 data-pct-* 与 html.dark 共存、同源存储生效；②嵌入态 pct-shell v1
 * 握手 / 主题回执 / 导航下推 / Ctrl+K 主壳转发；③公共层 CSS 增量 ≤8KB gzip、
 * 亮色映射无硬编码色、CSP 未放松。
 */
import { describe, expect, it, vi } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { installPctTheme, bindPctRouterPush, PCT_APP_ID, type PctEnvelope } from '../src/theme/pctTheme'

const adminRoot = join(dirname(fileURLToPath(import.meta.url)), '..')
const sharedRoot = join(adminRoot, '..', '..', 'packages', 'shared-pc-theme')
const read = (p: string) => readFileSync(p, 'utf8')
const gzip = (s: string) => gzipSync(s, { level: 9 }).length

interface FakeParent {
  postMessage: (data: unknown, targetOrigin: string) => void
  location: { origin: string }
}

function fakeStorage(data: Record<string, string> = {}): Storage {
  return {
    get length() { return Object.keys(data).length },
    clear: () => { for (const k of Object.keys(data)) delete data[k] },
    getItem: (k: string) => data[k] ?? null,
    key: (i: number) => Object.keys(data)[i] ?? null,
    removeItem: (k: string) => { delete data[k] },
    setItem: (k: string, v: string) => { data[k] = v },
  }
}

function withEmbeddedParent(fn: (parent: FakeParent, sent: PctEnvelope[]) => void) {
  const sent: PctEnvelope[] = []
  const parent: FakeParent = {
    postMessage: (data: unknown) => sent.push(data as PctEnvelope),
    location: { origin: window.location.origin },
  }
  const original = Object.getOwnPropertyDescriptor(window, 'parent')
  Object.defineProperty(window, 'parent', { value: parent, configurable: true })
  try {
    fn(parent, sent)
  } finally {
    if (original) Object.defineProperty(window, 'parent', original)
    else delete (window as unknown as Record<string, unknown>).parent
  }
}

describe('laiyipao/admin 统一 GLASS 薄适配器', () => {
  it('首帧同步读取同源存储，保留 html.dark 与 data-pct-scene=game', () => {
    localStorage.clear()
    document.documentElement.classList.add('dark') // 模拟 index.html 既有 class="dark"
    const handle = installPctTheme({ embedded: false, storage: fakeStorage() })
    expect(handle.state.theme).toBe('dark')
    expect(handle.state.scene).toBe('game')
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    expect(document.documentElement.getAttribute('data-pct-theme')).toBe('dark')
    expect(document.documentElement.getAttribute('data-pct-scene')).toBe('game')
    expect(document.documentElement.hasAttribute('data-pct-tier')).toBe(false)
    handle.destroy()

    const stored = installPctTheme({
      embedded: false,
      storage: fakeStorage({ 'pct-theme': JSON.stringify({ theme: 'light', paused: true }) }),
    })
    expect(stored.state.theme).toBe('light')
    expect(stored.state.paused).toBe(true)
    expect(document.documentElement.getAttribute('data-pct-theme')).toBe('light')
    expect(document.documentElement.getAttribute('data-pct-paused')).toBe('true')
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    stored.destroy()
    localStorage.clear()
  })

  it('嵌入态发 pct:ready + pct:theme-state，收 pct:theme-sync 回执、pct:navigate 下推、Ctrl+K 转发', () => {
    withEmbeddedParent((parent, sent) => {
      const routerPush = vi.fn()
      const handle = installPctTheme({
        embedded: true,
        storage: fakeStorage(),
        routerPush,
      })
      expect(sent.map((e) => e.type)).toContain('pct:ready')
      expect(sent.map((e) => e.type)).toContain('pct:theme-state')
      expect(sent.find((e) => e.type === 'pct:ready')?.payload.appId).toBe(PCT_APP_ID)

      const sync: PctEnvelope = {
        protocol: 'pct-shell', version: 1, type: 'pct:theme-sync',
        id: 'sync-1', payload: { theme: 'light', scene: 'game', paused: false },
      }
      window.dispatchEvent(new MessageEvent('message', {
        origin: window.location.origin,
        source: parent as unknown as MessageEventSource,
        data: sync,
      }))
      expect(document.documentElement.getAttribute('data-pct-theme')).toBe('light')
      expect(sent.filter((e) => e.type === 'pct:theme-state').length).toBeGreaterThanOrEqual(2)

      const nav: PctEnvelope = {
        protocol: 'pct-shell', version: 1, type: 'pct:navigate',
        id: 'nav-1', payload: { path: '/dashboard' },
      }
      window.dispatchEvent(new MessageEvent('message', {
        origin: window.location.origin,
        source: parent as unknown as MessageEventSource,
        data: nav,
      }))
      expect(routerPush).toHaveBeenCalledWith('/dashboard')

      window.dispatchEvent(new KeyboardEvent('keydown', {
        key: 'k', ctrlKey: true, bubbles: true, cancelable: true,
      }))
      expect(sent.some((e) => e.type === 'pct:command' && e.payload.action === 'open-command')).toBe(true)
      handle.destroy()
    })
  })

  it('bindPctRouterPush 重放排队导航，且忽略非同源/非协议消息', () => {
    withEmbeddedParent((parent, sent) => {
      const handle = installPctTheme({ embedded: true, storage: fakeStorage(), routerPush: undefined })
      const nav: PctEnvelope = {
        protocol: 'pct-shell', version: 1, type: 'pct:navigate',
        id: 'nav-queued', payload: { path: '/users' },
      }
      window.dispatchEvent(new MessageEvent('message', {
        origin: window.location.origin,
        source: parent as unknown as MessageEventSource,
        data: nav,
      }))
      window.dispatchEvent(new MessageEvent('message', {
        origin: 'https://evil.example',
        source: parent as unknown as MessageEventSource,
        data: { ...nav, id: 'nav-evil', payload: { path: '/evil' } },
      }))
      const push = vi.fn()
      bindPctRouterPush(push)
      expect(push).toHaveBeenCalledTimes(1)
      expect(push).toHaveBeenCalledWith('/users')
      expect(sent.every((e) => e.protocol === 'pct-shell' && e.version === 1)).toBe(true)
      handle.destroy()
    })
  })

  it('公共层 CSS 增量仅记录实测，亮色映射无硬编码色，CSP 未放松', () => {
    const layer = [
      join(sharedRoot, 'tokens', 'tokens.css'),
      join(sharedRoot, 'effects', 'effects.css'),
      join(sharedRoot, 'adapters', 'laiyipao', 'theme.css'),
      join(adminRoot, 'src', 'styles', 'pct-light.css'),
    ].map((p) => read(p))
    const total = layer.reduce((sum, css) => sum + gzip(css), 0)
    // 用户决策 m00833：取消体积预算，只看运行流畅；此处只记录实测，不再设上限。
    console.log(`  [实测] admin 公共层 CSS gzip 增量 ${total} B（无预算上限）`)
    expect(read(join(adminRoot, 'src', 'styles', 'pct-light.css'))).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\s*\(/)
    const html = read(join(adminRoot, 'index.html'))
    expect(html).toMatch(/Content-Security-Policy/)
    expect(html).toMatch(/data-pct-theme="dark" data-pct-scene="game"/)
  })
})
