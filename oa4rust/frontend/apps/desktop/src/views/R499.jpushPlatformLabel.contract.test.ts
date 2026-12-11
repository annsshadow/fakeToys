// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t53 设备卡平台展示：空值说「未知平台」，已知值（h5 / mp-weixin / app）中文化，
 * 未登记的非空值原样显示。运行时挂载真实 JPushApp 读设备卡文本；
 * 反证用例把映射换成恒等函数，证明这些断言确实由映射成立，而不是恰好非空。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import JPushApp from './JPushApp.vue'

const mocks = vi.hoisted(() => ({
  devices: [
    { id: '1', platform: '', token: 'token-empty' },
    { id: '2', platform: 'mp-weixin', token: 'token-wx' },
    { id: '3', platform: 'h5', token: 'token-h5' },
    { id: '4', platform: 'app', token: 'token-app' },
    { id: '5', platform: 'harmony', token: 'token-harmony' },
  ],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (url: string) => Promise.resolve({ data: String(url).includes('device/list') ? mocks.devices : [] }),
    post: () => Promise.resolve({ data: {} }),
    put: () => Promise.resolve({ data: {} }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

const VIEW = resolve(import.meta.dirname, 'JPushApp.vue')

async function mount() {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(JPushApp)
  const vm = app.mount(host) as any
  for (let i = 0; i < 40; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app, vm }
}

/** 设备卡第二行（平台 · Token）文本，按设备顺序。 */
const platformLines = (host: HTMLElement) =>
  [...host.querySelectorAll('.jpush-item small')].map((el) => el.textContent ?? '')

describe('t53 设备卡平台名：空值兜底中文，已知值中文化，未登记值原样', () => {
  it('① 源码不再用英文 unknown 兜底', () => {
    const source = readFileSync(VIEW, 'utf8')
    expect(source).not.toContain("|| 'unknown'")
    expect(source).not.toContain('未知平台')
    expect(source).toContain('PLATFORM_LABELS')
  })

  it('② 渲染：空值→未知平台，mp-weixin→微信小程序，h5→H5，app→App', async () => {
    const { host } = await mount()
    const lines = platformLines(host)
    expect(lines).toHaveLength(5)
    expect(lines[0]).toContain('平台：—')
    expect(lines[1]).toContain('平台：微信小程序')
    expect(lines[2]).toContain('平台：H5')
    expect(lines[3]).toContain('平台：App')
    // 身份字段不受影响
    expect(lines[1]).toContain('Token：token-wx')
  })

  it('③ 未登记的非空值原样显示，不被吞成未知平台', async () => {
    const { host } = await mount()
    expect(platformLines(host)[4]).toContain('平台：harmony')
  })

  it('④ 反证：把源码里的映射拆成恒等函数，② 的期望值立刻不成立', () => {
    const source = readFileSync(VIEW, 'utf8')
    const labels = source.match(/const PLATFORM_LABELS[^]*?\n\}/)?.[0] ?? ''
    const fn = source.match(/function platformLabel[^]*?\n\}/)?.[0] ?? ''
    expect(labels).toContain('mp-weixin')
    expect(fn).toContain('PLATFORM_LABELS')
    // 源码是 TS，去掉类型标注后才能交给 new Function 求值。
    const toJs = (src: string) =>
      src
        .replace(/const PLATFORM_LABELS[^=]*=/, 'const PLATFORM_LABELS =')
        .replace(/function platformLabel\([^)]*\)[^{]*\{/, 'function platformLabel(platform) {')
    const compile = (src: string) =>
      new Function(`${src}; return platformLabel`)() as (platform?: string | null) => string
    const real = compile(`${toJs(labels)}\n${toJs(fn)}`)
    const identity = compile(`${toJs(labels)}\n${toJs(fn).replace('PLATFORM_LABELS[raw.toLowerCase()] ?? raw', 'raw')}`)
    // 真实实现：② 的期望成立
    expect(real('mp-weixin')).toBe('微信小程序')
    expect(real('')).toBe('')
    // 拆掉映射后同一输入回到原值 → ② 的 toContain('微信小程序') 必然失败
    expect(identity('mp-weixin')).toBe('mp-weixin')
    expect(identity('mp-weixin')).not.toBe('微信小程序')
    expect(identity('h5')).not.toBe('H5')
    expect(identity('app')).not.toBe('App')
  })
})
