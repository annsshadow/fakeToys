// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Settings 保存重入守卫（行为版，t796）。
 *
 * 原文件 2 条源码文本断言（persistBody 顺序检查 + 三按钮 disabled 文本匹配）。
 * 本版真挂载 Settings，mock @oa4rust/sdk 传输层与 toast，用可控 deferred
 * 让 POST 挂起，断言真实行为：
 *  - POST 挂起时连点两次只发一次请求（重入守卫）；
 *  - settle 后按钮恢复可点（finally 复位）；
 *  - 三个分组的保存按钮在 pending 态都 disabled（共用 saving）。
 * 断言判据只有 DOM 与请求，不对源码文本做匹配。
 *
 * 源码文本断言被以下行为断言覆盖（见 note 2026-12-20-136）：
 *  - persistBody 顺序 → 用例①②③（守卫/占用/复位的运行时效果）；
 *  - 三按钮 disabled 文本 → 用例③（真 DOM disabled）。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  posts: [] as Array<{ path: string; body: any }>,
  gate: null as null | { promise: Promise<unknown>; resolve: (v: unknown) => void },
  toast: { success: [] as string[], error: [] as string[] },
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (_path: string) => Promise.resolve({ data: [] }),
    post: (path: string, body?: unknown) => {
      H.posts.push({ path, body })
      return H.gate ? H.gate.promise : Promise.resolve({})
    },
  },
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (m: string) => H.toast.success.push(String(m)),
    error: (m: string) => H.toast.error.push(String(m)),
  },
}))

function makeGate() {
  let resolve!: (v: unknown) => void
  const promise = new Promise<unknown>((res) => {
    resolve = res
  })
  return { promise, resolve }
}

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

function submitNow(host: HTMLElement): void {
  const form = host.querySelector('.s-panel form') as HTMLFormElement | null
  if (!form) throw new Error('未找到当前分组表单')
  form.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
}

function saveBtn(host: HTMLElement): HTMLButtonElement {
  const btn = host.querySelector('.s-panel form .save-btn') as HTMLButtonElement | null
  if (!btn) throw new Error('未找到保存按钮')
  return btn
}

beforeEach(() => {
  H.posts.length = 0
  H.gate = null
  H.toast.success.length = 0
  H.toast.error.length = 0
  document.body.innerHTML = ''
})

describe('Settings 保存重入守卫（行为）', () => {
  it('① POST 挂起时连点两次只发一次请求（重入守卫）', async () => {
    H.gate = makeGate()
    const { host, unmount } = await mount()
    submitNow(host)
    submitNow(host)
    await flush()
    expect(H.posts.length).toBe(1)
    expect(H.posts[0]?.path).toBe('/config')
    H.gate.resolve({})
    await flush()
    unmount()
  })

  it('② POST settle 后按钮恢复可点（finally 复位）', async () => {
    H.gate = makeGate()
    const { host, unmount } = await mount()
    submitNow(host)
    await flush()
    expect(saveBtn(host).disabled).toBe(true)
    H.gate.resolve({})
    await flush()
    expect(saveBtn(host).disabled).toBe(false)
    unmount()
  })

  it('③ 三个分组的保存按钮在 pending 态都 disabled', async () => {
    H.gate = makeGate()
    const { host, unmount } = await mount()
    submitNow(host)
    await flush()
    expect(saveBtn(host).disabled).toBe(true)
    tab(host, '安全设置').click()
    await flush()
    expect(saveBtn(host).disabled).toBe(true)
    tab(host, '通知配置').click()
    await flush()
    expect(saveBtn(host).disabled).toBe(true)
    H.gate.resolve({})
    await flush()
    expect(saveBtn(host).disabled).toBe(false)
    unmount()
  })
})
