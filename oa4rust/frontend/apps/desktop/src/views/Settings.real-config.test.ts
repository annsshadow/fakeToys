// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Settings 系统参数真实读写（行为版，t756）。
 *
 * 原文件对 Settings.vue 做源码文本断言（9 条）。本版真挂载 Settings，
 * mock @oa4rust/sdk 传输层与 toast，断言真实 DOM 与真实请求：
 *  - 预览横幅/假保存文案不出现在 DOM；
 *  - 挂载即 GET /config/system，保存 POST /config { configs }；
 *  - 装载按表单类型还原（数字/布尔），保存统一字符串落库。
 * 断言判据只有 DOM 与请求，不对源码文本做匹配。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  gets: [] as string[],
  posts: [] as Array<{ path: string; body: any }>,
  config: [] as Array<{ name: string; value?: string }>,
  toast: { success: [] as string[], error: [] as string[] },
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.gets.push(path)
      if (path === '/config/system') return Promise.resolve({ data: H.config })
      return Promise.resolve({ data: null })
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

async function submitActiveForm(host: HTMLElement): Promise<void> {
  const form = host.querySelector('.s-panel form') as HTMLFormElement | null
  if (!form) throw new Error('未找到当前分组表单')
  form.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
  await flush()
}

beforeEach(() => {
  H.gets.length = 0
  H.posts.length = 0
  H.config = []
  H.toast.success.length = 0
  H.toast.error.length = 0
  document.body.innerHTML = ''
})

describe('Settings 系统参数真实读写（行为）', () => {
  it('①预览横幅与假保存提示不出现在 DOM', async () => {
    const { host, unmount } = await mount()
    const text = host.textContent ?? ''
    expect(text).not.toContain('backend-off')
    expect(text).not.toContain('暂未启用（后端 501）')
    expect(text).not.toContain('功能预览态')
    expect(host.querySelector('[data-testid="settings-header"]')?.textContent).toContain('系统设置')
    unmount()
  })

  it('②装载走真读端点，保存走真 UPSERT 端点', async () => {
    const { host, unmount } = await mount()
    expect(H.gets).toContain('/config/system')
    await submitActiveForm(host)
    expect(H.posts).toHaveLength(1)
    expect(H.posts[0].path).toBe('/config')
    expect(Array.isArray(H.posts[0].body?.configs)).toBe(true)
    expect(H.toast.success).toContain('系统参数已保存')
    unmount()
  })

  it('③装载按表单类型还原（数字/布尔），保存统一字符串落库', async () => {
    H.config = [
      { name: 'systemName', value: '真实系统' },
      { name: 'minPwdLen', value: '12' },
      { name: 'allowRegister', value: 'true' },
    ]
    const { host, unmount } = await mount()
    const nameInput = host.querySelector('#cfgName') as HTMLInputElement
    expect(nameInput.value).toBe('真实系统')

    tab(host, '安全设置').click()
    await flush()
    expect((host.querySelector('#cfgPwdLen') as HTMLInputElement).value).toBe('12')
    expect(host.querySelector('#cfgRegister option:checked')?.textContent).toBe('是')

    await submitActiveForm(host)
    const configs: Array<{ name: string; value: unknown }> = H.posts[0].body.configs
    expect(configs).toContainEqual({ name: 'minPwdLen', value: '12', category: 'system' })
    expect(configs).toContainEqual({ name: 'allowRegister', value: 'true', category: 'system' })
    unmount()
  })
})
