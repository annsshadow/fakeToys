// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R494 日历留言前端读写闭环契约（行为级活断言）。
 *
 * 门面 messageList/messageCreate 用 mock api 记录真实调用；CalendarApp 用 jsdom
 * createApp 真挂载，断言读调用、留言 DOM 渲染、写调用与写后重新拉取列表。
 * 反证：注释掉 CalendarApp 任一调用，本文件必须变红（见 note 108）。
 *
 * t709：原 5 条中 it1/it2 已是 mock 行为断言保留；it3 门面源码字面冗余（被 it1/it2
 * 精确端点断言覆盖）删除；it4 源码断言改为真挂载行为断言；it5 模板源码断言改为
 * 渲染后 DOM textContent 断言。
 */
// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body?: unknown }>,
  calendars: [] as Array<{ id: string; name: string; color?: string }>,
  messages: [] as Array<{ id: string; title: string; body: string; calendarId: string }>,
  postFail: false,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string, body?: unknown) => {
      H.calls.push({ method: 'GET', path, body })
      if (path === '/calendar/calendar/list/my') return { data: { data: { my_calendars: H.calendars } } }
      if (path === '/calendar_assemble_control/message/list') return { data: { data: H.messages } }
      if (path === '/calendar/event/list/filter') return { data: [] }
      return { data: {} }
    }),
    post: vi.fn(async (path: string, body?: unknown) => {
      H.calls.push({ method: 'POST', path, body })
      if (H.postFail) throw new Error('网络中断')
      return { data: {}, type: 'success' }
    }),
    put: vi.fn(async (path: string, body?: unknown) => {
      H.calls.push({ method: 'PUT', path, body })
      return { data: [] }
    }),
    delete: vi.fn(async (path: string, body?: unknown) => {
      H.calls.push({ method: 'DELETE', path, body })
      return { data: {} }
    }),
    patch: vi.fn(async (path: string, body?: unknown) => {
      H.calls.push({ method: 'PATCH', path, body })
      return { data: {} }
    }),
  },
  useSession: () => ({ state: { user: { name: '测试用户', roles: [] } } }),
  ApiError: class ApiError extends Error {},
  extractErrorMessage: (r: any) => String(r?.message ?? r?.data?.message ?? ''),
  isRequestCancelled: () => false,
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { name: '测试用户', roles: [] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => { data.value = v })
      .catch((e: unknown) => { error.value = e; isError.value = true })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

// 组织选择器/无关子组件按需 stub，避免它们各自的 store/router 依赖进入挂载图。
vi.mock('@oa4rust/ui', () => ({
  AsyncState: { setup: () => () => h('div') },
  EmptyState: { setup: () => () => h('div') },
}))
vi.mock('./utils/localPrompt', () => ({
  LocalPromptHost: { setup: () => () => h('div', { 'data-testid': 'local-prompt-host' }) },
}))
vi.mock('./views/ListLoadError.vue', () => ({
  default: { setup: () => () => h('div') },
}))

async function flush(): Promise<void> {
  for (let i = 0; i < 80; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountCalendar() {
  const { default: CalendarApp } = await import('./views/CalendarApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(CalendarApp)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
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

function setInput(el: HTMLInputElement, value: string): void {
  el.value = value
  el.dispatchEvent(new Event('input', { bubbles: true }))
}

beforeEach(() => {
  H.calls.length = 0
  H.calendars = [{ id: 'cal-1', name: '测试日历', color: '#1462be' }]
  H.messages = [{ id: 'm-1', title: '第一条留言', body: '下午三点', calendarId: 'cal-1' }]
  H.postFail = false
})

describe('R494 日历留言前端读写闭环（行为级）', () => {
  it('门面 messageList 仍发 GET /calendar_assemble_control/message/list', async () => {
    const { calendarDeepApi } = await import('../../../packages/apis/src/index')
    await calendarDeepApi.messageList()
    expect(H.calls).toEqual([{ method: 'GET', path: '/calendar_assemble_control/message/list', body: undefined }])
  })

  it('门面 messageCreate 发 POST /calendar_assemble_control/message 且透传 calendarId/title/body', async () => {
    const { calendarDeepApi } = await import('../../../packages/apis/src/index')
    const payload = { calendarId: 'cal-1', title: '周会提醒', body: '下午三点' }
    await calendarDeepApi.messageCreate(payload)
    expect(H.calls).toEqual([{ method: 'POST', path: '/calendar_assemble_control/message', body: payload }])
  })

  it('行为：挂载即拉取本人留言列表（GET message/list）', async () => {
    const { unmount } = await mountCalendar()
    expect(
      H.calls.some((c) => c.method === 'GET' && c.path === '/calendar_assemble_control/message/list'),
      '挂载后应发出留言读取调用',
    ).toBe(true)
    unmount()
  })

  it('行为：留言列表真渲染为可见条目（标题/正文/日历名）', async () => {
    const { host, unmount } = await mountCalendar()
    const items = host.querySelectorAll('[data-testid="calendar-message-item"]')
    expect(items, '留言条目应真渲染到 DOM').toHaveLength(1)
    const text = items[0].textContent ?? ''
    expect(text).toContain('第一条留言')
    expect(text).toContain('下午三点')
    expect(text).toContain('测试日历')
    unmount()
  })

  it('行为：选中日历→发布留言→POST 写调用→写后重新拉取列表', async () => {
    const { host, unmount } = await mountCalendar()
    const chip = host.querySelector('[data-testid="calendar-scope-tabs"] .cal-chip') as HTMLButtonElement
    expect(chip, '「我的日历」chip 应存在').toBeTruthy()
    chip.click()
    await flush()

    const title = host.querySelector('input[aria-label="留言标题"]') as HTMLInputElement
    const body = host.querySelector('input[aria-label="留言内容"]') as HTMLInputElement
    expect(title, '留言标题输入框应存在').toBeTruthy()
    expect(body, '留言内容输入框应存在').toBeTruthy()
    setInput(title, '周会提醒')
    setInput(body, '下午三点')
    await flush()
    const form = host.querySelector('form[data-testid="calendar-message-form"]') as HTMLFormElement
    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    await flush()

    const postIdx = H.calls.findIndex(
      (c) => c.method === 'POST' && c.path === '/calendar_assemble_control/message',
    )
    expect(postIdx, '应发出留言写调用').toBeGreaterThan(-1)
    expect(H.calls[postIdx].body).toEqual({ calendarId: 'cal-1', title: '周会提醒', body: '下午三点' })
    expect(
      H.calls.slice(postIdx + 1).some((c) => c.method === 'GET' && c.path === '/calendar_assemble_control/message/list'),
      '写成功后应重新拉取留言列表',
    ).toBe(true)
    unmount()
  })

  it('行为：用户可见文案不暴露端点路径、字段列名或后端文件名', async () => {
    const { host, unmount } = await mountCalendar()
    const text = host.textContent ?? ''
    expect(text.trim(), '渲染文本不应为空（挂载失败会让守卫空转）').not.toBe('')
    expect(text, '出现 HTTP 方法 + 路由路径').not.toMatch(/\b(?:GET|POST|PUT|DELETE|PATCH)\s+\//)
    expect(text, '出现端点路径').not.toContain('calendar_assemble_control')
    expect(text, '出现字段列名').not.toMatch(/calendarId|cal_message|createTime/)
    expect(text, '出现后端文件名').not.toContain('u2.rs')
    unmount()
  })
})
