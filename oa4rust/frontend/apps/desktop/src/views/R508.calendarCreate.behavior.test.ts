// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R508 行为断言（t724）：日历「新建日程」入口的结构/事件/绑定不再用源码文本断言。
 *
 * 真挂载 CalendarApp，点击 data-testid=calendar-create-entry，断言表单展开，
 * 提交时真的走到门面（api 调用）。样式令牌类断言仍保留在 R508 契约里（理由见 note）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  writes: [] as Array<{ verb: string; path: string }>,
}))

vi.mock('@oa4rust/sdk', () => {
  const write = (verb: string) => async (path: string) => {
    H.writes.push({ verb, path })
    return { type: 'success', data: {} }
  }
  return {
    api: {
      get: async () => ({ type: 'success', data: [], count: 0 }),
      post: write('post'),
      put: write('put'),
      delete: write('delete'),
      upload: async () => ({ type: 'success', data: {} }),
    },
    useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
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
    return {
      data,
      error: { value: null },
      isLoading: { value: false },
      isError: { value: false },
      refetch: () => {},
    }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: {}, params: {} }),
  useRouter: () => ({ push: () => {} }),
}))

async function mountCalendar() {
  const { default: View } = await import('./CalendarApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

describe('R508 行为：新建日程入口', () => {
  beforeEach(() => {
    H.writes = []
  })

  it('点击入口展开表单，提交后真的发出写请求', async () => {
    const { host, unmount } = await mountCalendar()
    const entry = host.querySelector('[data-testid="calendar-create-entry"]') as HTMLElement | null
    expect(entry, '新建日程入口必须存在').not.toBeNull()
    expect(host.querySelector('[data-testid="calendar-create-form"]')).toBeNull()

    entry!.click()
    await nextTick()
    const form = host.querySelector('[data-testid="calendar-create-form"]') as HTMLFormElement | null
    expect(form, '点击后表单必须展开').not.toBeNull()
    // v-model 绑定：表单里至少有两个可输入控件（名称 / 颜色）
    expect(form!.querySelectorAll('input').length).toBeGreaterThanOrEqual(2)
    const nameInput = form!.querySelector('input[aria-label="日历名称"]') as HTMLInputElement
    nameInput.value = '测试日历'
    nameInput.dispatchEvent(new Event('input'))
    await nextTick()

    form!.dispatchEvent(new Event('submit'))
    await new Promise((r) => setTimeout(r, 20))
    await nextTick()
    expect(H.writes.length, '提交必须真的走门面发出写请求').toBeGreaterThan(0)
    unmount()
  })
})
