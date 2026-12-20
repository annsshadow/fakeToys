// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * JPushApp 请求面契约（t731：源码文本断言 → 真挂载行为断言）。
 *
 * 旧判据读 `JPushApp.vue` 源码，逐条断言「does not query / auto-run X」（68 条计数，
 * 其中 25 个 it）。现在真挂载视图，用**实际发出的请求清单**一次性覆盖这些否定断言：
 *
 * - 挂载期恰好两条 GET（设备清单、模板清单，顺序固定）⇒ 任何多余的读端点、重复查询、
 *   占位路径、写端点 GET 都会让清单不相等；
 * - 推送配置只在点「推送配置」之后发一次 ⇒ 覆盖「挂载期不得自动调用」。
 *
 * 与 `JPushApp.behavior.test.ts`（t690）互补：那一份判「只发 GET、不 GET 写端点、至少取数」，
 * 本份判「请求面恰好是这两条 + 点击触发的那一条」。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
  devices: [] as Array<Record<string, unknown>>,
  templates: [] as Array<Record<string, unknown>>,
}))

vi.mock('@oa4rust/sdk', () => {
  const get = (path: string) => {
    H.calls.push({ verb: 'get', path })
    if (path === '/jpush/device/list') {
      return Promise.resolve({ type: 'success', data: H.devices })
    }
    if (path === '/jpush/template/list') {
      return Promise.resolve({ type: 'success', data: H.templates })
    }
    if (path === '/jpush_assemble_control/device/config/push/type') {
      return Promise.resolve({ type: 'success', data: { pushType: 'h5', count: 2 } })
    }
    return Promise.resolve({ type: 'success', data: [] })
  }
  const record = (verb: string) => (path: string) => {
    H.calls.push({ verb, path })
    return Promise.resolve({ type: 'success', data: {} })
  }
  return {
    api: { get, post: record('post'), put: record('put'), delete: record('delete'), upload: record('upload') },
    useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'], roleList: ['admin'] } } }),
  }
})

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = { value: null as unknown }
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((v) => {
        data.value = v
      })
      .catch(() => {})
    return { data, error: { value: null }, isLoading: { value: false }, isError: { value: false }, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
  useMutation: (opts: { mutationFn: (...a: unknown[]) => Promise<unknown> }) => ({
    mutate: (...a: unknown[]) => void opts.mutationFn(...a),
    mutateAsync: (...a: unknown[]) => opts.mutationFn(...a),
    isPending: { value: false },
  }),
}))

vi.mock('vue-router', () => ({
  useRouter: () => ({ push: () => {} }),
  useRoute: () => ({ query: {}, params: {} }),
}))

async function mountJpush(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: View } = await import('./JPushApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

const shape = () => H.calls.map((call) => `${call.verb} ${call.path}`)

describe('JPushApp 请求面（挂载行为）', () => {
  beforeEach(() => {
    H.calls = []
    H.devices = []
    H.templates = []
  })

  it('挂载期恰好两条 GET：设备清单 → 模板清单，顺序固定', async () => {
    const { unmount } = await mountJpush()
    try {
      expect(shape()).toEqual(['get /jpush/device/list', 'get /jpush/template/list'])
    } finally {
      unmount()
    }
  })

  it('推送配置只在点击之后发一次（挂载期零调用）', async () => {
    const { host, unmount } = await mountJpush()
    try {
      const configPath = 'get /jpush_assemble_control/device/config/push/type'
      expect(shape()).not.toContain(configPath)
      const button = Array.from(host.querySelectorAll('button')).find((node) =>
        (node.textContent ?? '').includes('推送配置'),
      ) as HTMLButtonElement
      expect(button, '找不到「推送配置」按钮').toBeTruthy()
      button.click()
      await new Promise((r) => setTimeout(r, 10))
      await nextTick()
      expect(shape().filter((entry) => entry === configPath)).toHaveLength(1)
    } finally {
      unmount()
    }
  })

  it('设备与模板清单真渲染进 DOM', async () => {
    H.devices = [{ id: 'd-1', platform: 'h5', token: 'abcdef1234567890', userId: 'u-1' }]
    H.templates = [{ id: 't-1', title: '模板一' }]
    const { host, unmount } = await mountJpush()
    try {
      expect(host.textContent).toContain('h5')
      expect(host.textContent).toContain('abcdef123456')
      const tab = Array.from(host.querySelectorAll('button')).find((node) =>
        (node.textContent ?? '').includes('推送模板'),
      ) as HTMLButtonElement
      tab.click()
      await new Promise((r) => setTimeout(r, 10))
      await nextTick()
      expect(host.textContent).toContain('模板一')
    } finally {
      unmount()
    }
  })
})
