// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t982：desktop 全部 useQuery 调用点失败静默排查——真挂载断言。
 *
 * 修前三类静默：
 *   A) flowQuery（ApprovalTaskDetail）只取 data，失败时流转区仍渲染「暂无流转记录」空态；
 *   B) 当月 events（CalendarApp）只解构 data，失败时日历空格、无任何提示；
 *   C) recs query（AttendanceApp）副作用写 records，失败时保留空 records 且无错误卡。
 *
 * 每类断言：失败出现含目标文案的 role=alert（含原因与「重试」）、成功态不误报。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  failFlow: true,
  failEvents: true,
  failRecs: true,
  flowAttempts: 0,
  eventsAttempts: 0,
  recsAttempts: 0,
}))

const isFlow = (p: string) => p.includes('/worklog/list/workorworkcompleted/')
const isEvents = (p: string) => p.includes('/calendar/event/list/')
const isRecs = (p: string) => p.includes('/attendancedetail/filter/list')

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (isFlow(path)) {
        H.flowAttempts++
        if (H.failFlow && H.flowAttempts === 1) return Promise.reject(new Error('流转服务不可用'))
        return Promise.resolve({ type: 'success', data: [{ id: 'f1', action: '提交', person: '张三' }] })
      }
      if (isRecs(path)) {
        H.recsAttempts++
        // issue-617 后整月统计与当前页明细各自独立查询，断连期间两次请求均失败（不再是单发故障）
        if (H.failRecs) return Promise.reject(new Error('考勤服务不可用'))
        return Promise.resolve({ type: 'success', data: [] })
      }
      if (isEvents(path)) {
        H.eventsAttempts++
        if (H.failEvents && H.eventsAttempts === 1) return Promise.reject(new Error('日历服务不可用'))
        return Promise.resolve({ type: 'success', data: [] })
    }
      if (path === '/calendar/calendar/list/my') {
        return Promise.resolve({ type: 'success', data: { my_calendars: [{ id: 'cal-1', name: '工作日历' }] } })
      }
      if (path === '/calendar/calendar/cal-1') {
        return Promise.resolve({ type: 'success', data: { id: 'cal-1', name: '工作日历' } })
      }
      return Promise.resolve({ type: 'success', data: [] })
    },
    put: () => Promise.resolve({ type: 'success', data: [] }),
    post: () => Promise.resolve({ type: 'success', data: [] }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
  },
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'test-work' } }),
  useRouter: () => ({ push: () => {}, replace: () => {}, back: () => {} }),
}))

vi.mock('../utils/toast', () => ({ toast: { success: () => {}, error: () => {} } }))
vi.mock('../utils/localPrompt', () => ({
  LocalPromptHost: { name: 'LocalPromptHost', template: '<div />' },
  localPrompt: () => Promise.resolve(null),
}))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({
    state: { user: { name: 'admin', unique: 'u-t982', roles: ['admin'], mobile: '', email: '' } },
    init: () => Promise.resolve(),
  }),
}))

// 让每个 useQuery 的 queryFn 真跑、error 真设；三处 view 各自断言自己的区块。
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, isFetching: ref(false), isError: ref(false), refetch: run }
  },
  useMutation: () => ({ mutate: () => {} }),
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

async function settle(rounds = 300): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mount(path: string): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const mod = await import(path)
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(mod.default)
  app.component('router-link', { name: 'RouterLinkStub', props: ['to'], template: '<a><slot /></a>' })
  const { default: ListLoadError } = await import('./ListLoadError.vue')
  app.component('ListLoadError', ListLoadError)
  app.mount(host)
  await settle()
  return { host, app }
}

function alertWith(host: HTMLElement, keyword: string): HTMLElement | null {
  const alerts = Array.from(host.querySelectorAll('[role="alert"]')) as HTMLElement[]
  return alerts.find((a) => (a.textContent ?? '').includes(keyword)) ?? null
}

afterEach(() => {
  document.body.innerHTML = ''
  H.failFlow = true
  H.failEvents = true
  H.failRecs = true
  H.flowAttempts = 0
  H.eventsAttempts = 0
  H.recsAttempts = 0
})

describe('A) 审批详情流转记录加载失败提示（t982）', () => {
  it('flowQuery 失败 → 流转区出现 role=alert 提示，不再显示「暂无流转记录」空态', async () => {
    const { host, app } = await mount('./ApprovalTaskDetail.vue')
    const section = host.querySelector('[data-testid="task-flow-log"]') as HTMLElement
    expect(section, '流转记录区应渲染').not.toBeNull()
    const alert = alertWith(section, '流转记录加载失败')
    expect(alert, '失败时流转区应出现错误提示，不得静默显示空态').not.toBeNull()
    expect(alert!.textContent ?? '').toContain('流转服务不可用')
    expect(alert!.querySelector('button')?.textContent ?? '').toContain('重试')
    expect(section.textContent ?? '').not.toContain('暂无流转记录')
    app.unmount()
  })

  it('flowQuery 成功 → 流转区不误报错误、渲染记录', async () => {
    H.failFlow = false
    const { host, app } = await mount('./ApprovalTaskDetail.vue')
    const section = host.querySelector('[data-testid="task-flow-log"]') as HTMLElement
    expect(alertWith(section, '流转记录加载失败')).toBeNull()
    app.unmount()
  })
})

describe('B) 日历当月事件加载失败提示（t982）', () => {
  it('events 失败 → 日历区出现 role=alert 提示（含原因与重试）', async () => {
    const { host, app } = await mount('./CalendarApp.vue')
    const chip = host.querySelector('.cal-chip')
    expect(chip, '日历列表应加载出至少一个日历').not.toBeNull()
    ;(chip as HTMLElement).click()
    await settle()
    const alert = alertWith(host, '日程加载失败')
    expect(alert, '失败时日历区应出现错误提示，不得静默').not.toBeNull()
    expect(alert!.textContent ?? '').toContain('日历服务不可用')
    expect(alert!.querySelector('button')?.textContent ?? '').toContain('重试')
    app.unmount()
  })

  it('events 成功 → 日历区不误报错误', async () => {
    H.failEvents = false
    const { host, app } = await mount('./CalendarApp.vue')
    expect(alertWith(host, '日程加载失败')).toBeNull()
    app.unmount()
  })
})

describe('C) 考勤记录加载失败提示（t982）', () => {
  it('recs query 失败 → 考勤记录区出现 role=alert 提示（含原因与重试）', async () => {
    const { host, app } = await mount('./AttendanceApp.vue')
    const alert = alertWith(host, '考勤记录加载失败')
    expect(alert, '失败时考勤记录区应出现错误提示，不得静默空态').not.toBeNull()
    expect(alert!.textContent ?? '').toContain('考勤服务不可用')
    expect(alert!.querySelector('button')?.textContent ?? '').toContain('重试')
    app.unmount()
  })

  it('recs query 成功 → 考勤记录区不误报错误', async () => {
    H.failRecs = false
    const { host, app } = await mount('./AttendanceApp.vue')
    expect(alertWith(host, '考勤记录加载失败')).toBeNull()
    app.unmount()
  })
})
