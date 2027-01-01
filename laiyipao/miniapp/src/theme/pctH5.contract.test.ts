// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * @vitest-environment jsdom
 */
/**
 * laiyipao/miniapp H5 统一 GLASS 薄适配器与 H5 兼容边界守卫。
 *
 * 保护：①H5 仅注入共享语义/几何/动效子集与亮色映射，不注入 PC 专属玻璃层；
 * ②同源存储首帧同步、返回主壳入口、iframe 挂载时 pct-shell v1 握手；
 * ③tokens.css / common.css / vite.config.ts ES2020 红线未放松。
 */
import { describe, expect, it, vi } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { installPctH5Theme, pctH5Theme, PCT_APP_ID, RETURN_SHELL_ID, type PctEnvelope } from './pctH5'

const here = dirname(fileURLToPath(import.meta.url))
const miniRoot = join(here, '..', '..')
const sharedRoot = join(miniRoot, '..', '..', 'packages', 'shared-pc-theme')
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

describe('laiyipao/miniapp H5 统一 GLASS 薄适配器', () => {
  it('首帧同步读取同源存储，写入 data-pct-* 且挂载返回主壳入口', () => {
    pctH5Theme?.destroy()
    localStorage.clear()
    const handle = installPctH5Theme({ embedded: false, storage: fakeStorage() })
    expect(handle.state.theme).toBe('dark')
    expect(handle.state.scene).toBe('game')
    expect(document.documentElement.getAttribute('data-pct-theme')).toBe('dark')
    expect(document.documentElement.getAttribute('data-pct-scene')).toBe('game')
    expect(document.documentElement.hasAttribute('data-pct-tier')).toBe(false)
    const btn = document.getElementById(RETURN_SHELL_ID)
    expect(btn?.getAttribute('aria-label')).toBe('返回主壳')
    handle.destroy()
    expect(document.getElementById(RETURN_SHELL_ID)).toBeNull()

    const stored = installPctH5Theme({
      embedded: false,
      storage: fakeStorage({ 'pct-theme': JSON.stringify({ theme: 'light', paused: true }) }),
    })
    expect(stored.state.theme).toBe('light')
    expect(stored.state.paused).toBe(true)
    expect(document.documentElement.getAttribute('data-pct-theme')).toBe('light')
    expect(document.documentElement.getAttribute('data-pct-paused')).toBe('true')
    stored.destroy()
    localStorage.clear()
  })

  it('返回主壳入口同源跳转 /（独立运行态与 iframe 顶层态）', () => {
    const assign = vi.fn()
    const fakeWin = Object.create(window) as Window & { location: { assign: typeof assign } }
    Object.defineProperty(fakeWin, 'location', { value: { assign, origin: window.location.origin } })
    const handle = installPctH5Theme({ win: fakeWin, doc: document, embedded: false, storage: fakeStorage() })
    document.getElementById(RETURN_SHELL_ID)?.click()
    expect(assign).toHaveBeenCalledWith('/')
    handle.destroy()
  })

  it('iframe 内点击返回主壳跳转顶层；DOM 未就绪时等 DOMContentLoaded 再挂载', () => {
    const topAssign = vi.fn()
    const selfAssign = vi.fn()
    const fakeWin = Object.create(window) as Window & {
      top: { location: { assign: typeof topAssign } }
      location: { assign: typeof selfAssign }
    }
    Object.defineProperty(fakeWin, 'top', { value: { location: { assign: topAssign } } })
    Object.defineProperty(fakeWin, 'location', { value: { assign: selfAssign, origin: window.location.origin } })
    const parent = { postMessage: vi.fn(), location: { origin: window.location.origin } }
    const embeddedWin = Object.create(fakeWin) as Window
    Object.defineProperty(embeddedWin, 'parent', { value: parent })
    const handle = installPctH5Theme({ win: embeddedWin, doc: document, embedded: true, storage: fakeStorage() })
    document.getElementById(RETURN_SHELL_ID)?.click()
    expect(topAssign).toHaveBeenCalledWith('/')
    expect(selfAssign).not.toHaveBeenCalled()
    handle.destroy()

    // 模拟 body 尚未就绪的首帧：隐藏 body 后触发 DOMContentLoaded 才挂载返回入口
    const originalBody = Object.getOwnPropertyDescriptor(document, 'body')
    Object.defineProperty(document, 'body', { value: null, configurable: true })
    const pending = installPctH5Theme({ doc: document, embedded: false, storage: fakeStorage() })
    expect(document.getElementById(RETURN_SHELL_ID)).toBeNull()
    if (originalBody) Object.defineProperty(document, 'body', originalBody)
    else Reflect.deleteProperty(document, 'body')
    document.dispatchEvent(new Event('DOMContentLoaded'))
    expect(document.getElementById(RETURN_SHELL_ID)).not.toBeNull()
    pending.destroy()
    document.getElementById(RETURN_SHELL_ID)?.remove()
  })

  it('损坏的同源存储与安全限制不阻塞首帧主题', () => {
    const corrupt = installPctH5Theme({
      embedded: false,
      storage: fakeStorage({ 'pct-theme': '{bad-json' }),
    })
    expect(corrupt.state.theme).toBe('dark')
    corrupt.destroy()
    const blockedWin = Object.create(window) as Window
    Object.defineProperty(blockedWin, 'localStorage', {
      get: () => { throw new Error('Storage disabled') },
    })
    const blocked = installPctH5Theme({ win: blockedWin, doc: document, embedded: false })
    expect(blocked.state.scene).toBe('game')
    blocked.destroy()
  })

  it('iframe 挂载时发 pct:ready + pct:theme-state，并对 pct:theme-sync 回执', () => {
    withEmbeddedParent((parent, sent) => {
      const handle = installPctH5Theme({ embedded: true, storage: fakeStorage() })
      expect(sent.map((e) => e.type)).toContain('pct:ready')
      expect(sent.map((e) => e.type)).toContain('pct:theme-state')
      expect(sent.find((e) => e.type === 'pct:ready')?.payload.appId).toBe(PCT_APP_ID)

      window.dispatchEvent(new MessageEvent('message', {
        origin: window.location.origin,
        source: parent as unknown as MessageEventSource,
        data: {
          protocol: 'pct-shell', version: 1, type: 'pct:theme-sync',
          id: 'sync-h5', payload: { theme: 'light', scene: 'game', paused: false },
        } satisfies PctEnvelope,
      }))
      expect(document.documentElement.getAttribute('data-pct-theme')).toBe('light')
      expect(sent.filter((e) => e.type === 'pct:theme-state').length).toBeGreaterThanOrEqual(2)
      handle.destroy()
    })
  })

  it('H5 兼容边界：公共层 CSS 仅记录实测、无 PC 玻璃层、无硬编码亮色、ES2020 未改', () => {
    const layer = [
      join(sharedRoot, 'tokens', 'tokens.h5.css'),
      join(sharedRoot, 'adapters', 'h5', 'theme.css'),
      join(miniRoot, 'src', 'styles', 'pct-h5-light.css'),
    ].map((p) => read(p))
    // 用户决策 m00833：取消体积预算，只看运行流畅；此处只记录实测，不再设上限。
    console.log(`  [实测] H5 公共层 CSS gzip 增量 ${layer.reduce((sum, css) => sum + gzip(css), 0)} B（无预算上限）`)
    expect(layer.join('\n')).not.toMatch(/--pct-glass-|backdrop-filter|color-mix|@property|mask-image|clip-path/)

    const main = read(join(miniRoot, 'src', 'main.ts'))
    expect(main).toMatch(/#ifdef H5/);
    expect(main).toMatch(/tokens\.h5\.css/);
    expect(main).toMatch(/adapters\/h5\/theme\.css/);
    expect(main).not.toMatch(/effects\/effects\.css|effects\/pc-glass\.css/);
    expect(main).toMatch(/fx\/h5\.js/);
    expect(main).toMatch(/loadPctH5Fx\(\)/);
    const h5Fx = [
      join(sharedRoot, 'src', 'h5-fx.css'),
      join(sharedRoot, 'fx', 'pct-h5-fx.css'),
    ].map((p) => read(p)).join('\n');
    expect(h5Fx).not.toMatch(/--pct-glass-|backdrop-filter|color-mix|@property|mask-image|clip-path/);

    const tokens = read(join(miniRoot, 'src', 'styles', 'tokens.css'))
    expect(tokens).toContain('--lyp-token-version: lyp-tokens-v1');
    expect(read(join(miniRoot, 'vite.config.ts'))).toMatch(/target:\s*['"]es2020['"]/);
    expect(read(join(miniRoot, 'src', 'styles', 'common.css'))).toMatch(/animation-duration:\s*0\.01ms\s*!important/);
  })
})
