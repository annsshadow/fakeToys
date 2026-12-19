// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 审批详情的「返回状态」契约（可用性排查 ⑤）：
 *
 * 详情页可以从待办、抄送、工作台多处进入，但旧实现把「返回」与提交后的跳转都
 * 写死成 /approval/todo —— 从抄送页进来的人办完/看完被丢进一个不包含该条目的
 * 列表，还得自己再点回抄送。判据：
 *  - 有上一页（history.state.back 是站内路径）⇒ 返回与提交后都回那一页；
 *  - 深链直达（没有上一页）⇒ 回待办列表（既有行为，不回归）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  detail: { task_status: 'active', person: '张三', title: '报销审批', work: 'work-1' } as Record<string, unknown>,
  pushed: [] as unknown[],
  back: null as string | null,
  linkTo: null as unknown,
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-1' }, query: {} }),
  useRouter: () => ({
    push: (to: unknown) => {
      H.pushed.push(to)
    },
    options: { history: { state: { back: H.back } } },
  }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<unknown>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try {
        data.value = await opts.queryFn()
      } catch (err) {
        error.value = err
      } finally {
        isLoading.value = false
      }
    })
    return { data, error, isLoading, isError: ref(false), isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

// t441：视图新增 useSession（指派/转办可见性），给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-contract', roles: [] } } }),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ type: 'success', data: H.detail }),
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
  },
  ApiError: class ApiError extends Error {
    status = 0
  },
  extractErrorMessage: (response: any) => response?.message ?? '',
}))

// 视图的数据与动作全走 domainFacades 门面；只 mock sdk 的 api 不足以让任务数据出现。
vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  approvalTaskService: {
    getTaskDetail: () => Promise.resolve({ type: 'success', data: H.detail }),
    listAttachments: () => Promise.resolve({ type: 'success', data: [] }),
    listFlowLog: () => Promise.resolve({ type: 'success', data: [] }),
    approveTask: () => Promise.resolve({ type: 'success', data: {} }),
    rejectTask: () => Promise.resolve({ type: 'success', data: {} }),
    saveFormData: () => Promise.resolve({ type: 'success', data: {} }),
  },
}))

beforeEach(() => {
  H.detail = { task_status: 'active', person: '张三', title: '报销审批', work: 'work-1' }
  H.pushed = []
  H.back = null
  H.linkTo = null
})

afterEach(() => {
  document.body.innerHTML = ''
})

async function mountView() {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      H.linkTo = props.to
      return () => h('a', { href: String(props.to) }, slots.default?.())
    },
  })
  app.mount(host)
  for (let i = 0; i < 80; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

function approveButton(host: HTMLElement): HTMLButtonElement {
  const buttons = Array.from(host.querySelectorAll('.action-bar button')) as HTMLButtonElement[]
  const approve = buttons.find((b) => b.textContent?.includes('审批通过'))
  if (!approve) throw new Error('找不到「审批通过」按钮')
  return approve
}

async function clickWhenEnabled(host: HTMLElement): Promise<void> {
  let button: HTMLButtonElement | null = null
  for (let i = 0; i < 300; i++) {
    // 每轮重新取：数据到达后 Vue 可能整体替换按钮，抓旧节点会永远读到 disabled。
    button = approveButton(host)
    if (!button.disabled) break
    await Promise.resolve()
    await nextTick()
  }
  if (!button || button.disabled) {
    throw new Error(`「审批通过」按钮一直禁用（任务数据没加载出来）；页面文本：${host.textContent}`)
  }
  button.click()
  for (let i = 0; i < 80; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

describe('审批详情返回状态', () => {
  it('从抄送页进来：返回链接与提交后跳转都回抄送页', async () => {
    H.back = '/approval/cc'
    const { host } = await mountView()

    expect(H.linkTo, '返回链接写死了别的列表').toBe('/approval/cc')
    await clickWhenEnabled(host)

    expect(H.pushed, '提交后没回来源页').toEqual(['/approval/cc'])
  })

  it('深链直达（无上一页）：回待办列表，保持既有行为', async () => {
    H.back = null
    const { host } = await mountView()

    expect(H.linkTo).toBe('/approval/todo')
    await clickWhenEnabled(host)

    expect(H.pushed).toEqual(['/approval/todo'])
  })
})
