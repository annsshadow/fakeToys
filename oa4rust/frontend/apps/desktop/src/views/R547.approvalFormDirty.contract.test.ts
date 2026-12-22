// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R547（t176）审批详情表单只读态与脏检查回写契约：
 * - 任务不可办理时表单输入框 disabled，并给 role=note 只读说明；可办理时可编辑且无说明；
 * - 提交时只回写与加载基线不同的字段，未改动则完全不调用 saveFormData；
 * - 空表单显示诚实文案，审批动作仍可提交；
 * - R538 逐字锁定的既有回写调用形态（{ ...formValues }）由行为断言覆盖。
 * 行为断言版（t811 / note 088 #20）：真挂载 DOM + 调用断言，不再用源码文本守卫与内存变异元测试。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  puts: [] as Array<{ url: string; body: unknown }>,
  posts: [] as string[],
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-1' }, query: {} }),
  useRouter: () => ({ push: () => {} }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false }
    })
    return { data, error, isLoading, isError: ref(false), isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ type: 'success', data: H.detail }),
    post: (url: string) => { H.posts.push(url); return Promise.resolve({ type: 'success', data: {} }) },
    put: (url: string, body?: unknown) => { H.puts.push({ url, body }); return Promise.resolve({ type: 'success', data: {} }) },
    delete: () => Promise.resolve({ type: 'success', data: {} }),
  },
  ApiError: class ApiError extends Error { status = 0 },
  extractErrorMessage: (response: any) => response?.message ?? '',
}))

// t441：视图新增 useSession（指派/转办可见性），这里给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-r547', roles: [] } } }),
}))

const READONLY_NOTE = '任务不可办理时表单为只读展示。'
const EMPTY_TEXT = '该任务暂无结构化表单字段，审批动作仍可提交处理意见。'

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('../views/ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) },
  })
  app.mount(host)
  await settle()
  return { host, app }
}
function inputByLabel(host: HTMLElement, label: string): HTMLInputElement | null {
  return host.querySelector('input[aria-label="' + label + '"]') as HTMLInputElement | null
}
function approveButton(host: HTMLElement): HTMLButtonElement {
  return Array.from(host.querySelectorAll('.action-bar button')).find((b) => (b as HTMLButtonElement).textContent?.includes('审批通过')) as HTMLButtonElement
}
async function settle(): Promise<void> {
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
}

beforeEach(() => { H.detail = {}; H.puts = []; H.posts = [] })
afterEach(() => { document.body.innerHTML = '' })

describe('R547 审批表单只读态与脏检查：真挂载行为', () => {
  it('①不可办理（已完成）→ 输入框全部禁用且只读说明可见（role=note）', async () => {
    H.detail = { task_status: 'completed', work: 'work-1', formData: { reason: '差旅报销', days: 2 } }
    const { host, app } = await mountView()
    const inputs = Array.from(host.querySelectorAll('input')) as HTMLInputElement[]
    expect(inputs.length).toBe(2)
    expect(inputs.every((i) => i.disabled)).toBe(true)
    const note = host.querySelector('[data-testid="task-form-readonly-note"]') as HTMLElement
    expect(note.textContent).toContain(READONLY_NOTE)
    expect(note.getAttribute('role')).toBe('note')
    app.unmount()
  })

  it('②可办理（进行中）→ 输入框可编辑且无只读说明', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: '差旅报销' } }
    const { host, app } = await mountView()
    const input = inputByLabel(host, '事由')
    expect(input?.disabled).toBe(false)
    expect(host.querySelector('[data-testid="task-form-readonly-note"]')).toBeNull()
    app.unmount()
  })

  it('③只回写改过的字段（未改动键不进入请求体）', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: '差旅报销', days: 2 } }
    const { host, app } = await mountView()
    const input = inputByLabel(host, '事由') as HTMLInputElement
    input.value = '采购报销'
    input.dispatchEvent(new Event('input'))
    await settle()
    approveButton(host).click()
    await settle()
    expect(H.puts).toHaveLength(1)
    expect(H.puts[0].url).toContain('/processplatform/service/processing/data/work/work-1')
    expect(H.puts[0].body).toEqual({ reason: '采购报销' })
    app.unmount()
  })

  it('④全部未改动 → 完全不调用 saveFormData（审批动作仍提交）', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: '差旅报销', days: 2 } }
    const { host, app } = await mountView()
    approveButton(host).click()
    await settle()
    expect(H.puts).toHaveLength(0)
    expect(H.posts).toHaveLength(1)
    app.unmount()
  })

  it('⑤空表单 → 显示诚实文案，不伪造字段（覆盖原源码守卫⑨）', async () => {
    H.detail = { task_status: 'active', work: 'work-1' }
    const { host, app } = await mountView()
    expect(host.textContent).toContain(EMPTY_TEXT)
    expect(host.querySelectorAll('form input')).toHaveLength(0)
    // 空表单仍可提交审批动作
    approveButton(host).click()
    await settle()
    expect(H.puts).toHaveLength(0)
    expect(H.posts).toHaveLength(1)
    app.unmount()
  })
})
