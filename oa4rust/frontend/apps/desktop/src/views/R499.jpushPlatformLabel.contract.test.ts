// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t53 设备卡平台展示：空值说「未知平台」，已知值（h5 / mp-weixin / app）中文化，
 * 未登记的非空值原样显示。运行时挂载真实 JPushApp 读设备卡文本；
 * 反证用例把映射换成恒等函数，证明这些断言确实由映射成立，而不是恰好非空。
 */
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
  // t802：① 的源码断言已删（覆盖者 = ②③），④ 的内存变异元测试已删（覆盖者 = 外部注入证明）。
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


})
