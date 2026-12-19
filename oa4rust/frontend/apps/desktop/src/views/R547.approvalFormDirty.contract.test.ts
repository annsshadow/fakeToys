// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R547（t176）审批详情表单只读态与脏检查回写契约：
 * - 任务不可办理时表单输入框 disabled，并给 role=note 只读说明；可办理时可编辑且无说明；
 * - 提交时只回写与加载基线不同的字段，未改动则完全不调用 saveFormData；
 * - R538 逐字锁定的既有回写调用形态（{ ...formValues }）保留。
 * 正向 6 条 + 反证 3 条（源码变异必须判红）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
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

const VIEW = resolve(import.meta.dirname, 'ApprovalTaskDetail.vue')
const SRC = readFileSync(VIEW, 'utf8')
const READONLY_NOTE = '任务不可办理时表单为只读展示。'
const EMPTY_TEXT = '该任务暂无结构化表单字段，审批动作仍可提交处理意见。'

/** 正向守卫：输入框绑定可办理状态，且有 role=note 的只读说明。 */
function guardDisabled(src: string): void {
  if (!src.includes(':disabled="!actionable"')) throw new Error('表单输入框未绑定可办理状态')
  if (!src.includes('data-testid="task-form-readonly-note"') || !src.includes('role="note"')) throw new Error('缺只读说明')
  if (!src.includes(READONLY_NOTE)) throw new Error('只读说明文案被改')
}
/** 正向守卫：基线比较 + 脏检查，且既有回写调用形态仍在。 */
function guardDirtySave(src: string): void {
  if (!src.includes('formBaseline[key]')) throw new Error('缺加载基线比较')
  if (!src.includes('dirtyFormValues()')) throw new Error('缺脏检查')
  if (!src.includes('saveFormData(workId.value, { ...formValues })')) throw new Error('既有回写调用形态被改')
}
/** 正��守卫：空表单诚实文案必须保留。 */
function guardEmptyState(src: string): void {
  if (!src.includes(EMPTY_TEXT)) throw new Error('空表单文案被改')
}

const noDisabled = SRC.replace(':disabled="!actionable"', '')
const noDirty = SRC.replace(
  'for (const [key, value] of Object.entries(formValues)) if (value !== formBaseline[key]) changed[key] = value',
  'for (const [key, value] of Object.entries(formValues)) changed[key] = value',
)
const noEmptyText = SRC.replace(EMPTY_TEXT, '未填写表单')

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
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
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

describe('R547 审批表单只读态与脏检查：正向', () => {
  it('①源码：输入框绑定 !actionable，且有 role=note 只读说明', () => {
    expect(() => guardDisabled(SRC)).not.toThrow()
    expect(SRC).toContain(':disabled="!actionable"')
    expect(SRC).toContain('data-testid="task-form-readonly-note"')
  })

  it('②源码：加载基线 + 脏检查 + 既有回写调用形态', () => {
    expect(() => guardDirtySave(SRC)).not.toThrow()
    expect(SRC).toContain('const formBaseline = reactive<Record<string, string>>({})')
    expect(SRC).toContain('if (value !== formBaseline[key]) changed[key] = value')
  })

  it('③运行时：不可办理（已完成）→ 输入框全部禁用且只读说明可见', async () => {
    H.detail = { task_status: 'completed', work: 'work-1', formData: { reason: '差旅报销', days: 2 } }
    const { host, app } = await mountView()
    const inputs = Array.from(host.querySelectorAll('input')) as HTMLInputElement[]
    expect(inputs.length).toBe(2)
    expect(inputs.every((i) => i.disabled)).toBe(true)
    expect((host.querySelector('[data-testid="task-form-readonly-note"]') as HTMLElement).textContent).toContain(READONLY_NOTE)
    app.unmount()
  })

  it('④运行时：可办理（进行中）→ 输入框可编辑且无只读说明', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: '差旅报销' } }
    const { host, app } = await mountView()
    const input = inputByLabel(host, '事由')
    expect(input?.disabled).toBe(false)
    expect(host.querySelector('[data-testid="task-form-readonly-note"]')).toBeNull()
    app.unmount()
  })

  it('⑤运行时：只回写改过的字段（未改动键不进入请求体）', async () => {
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

  it('⑥运行时：全部未改动 → 完全不调用 saveFormData（审批动作仍提交）', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: '差旅报销', days: 2 } }
    const { host, app } = await mountView()
    approveButton(host).click()
    await settle()
    expect(H.puts).toHaveLength(0)
    expect(H.posts).toHaveLength(1)
    app.unmount()
  })
})

describe('R547 变异反证（必须判红）', () => {
  it('⑦去掉 :disabled="!actionable" → 判红', () => {
    expect(() => guardDisabled(SRC)).not.toThrow()
    expect(noDisabled).not.toBe(SRC)
    expect(() => guardDisabled(noDisabled)).toThrow(/未绑定可办理状态/)
  })

  it('⑧脏检查改回无条件全量回写 → 判红', () => {
    expect(() => guardDirtySave(SRC)).not.toThrow()
    expect(noDirty).not.toBe(SRC)
    expect(() => guardDirtySave(noDirty)).toThrow(/缺加载基线比较/)
  })

  it('⑨空表单文案被改 → 判红', () => {
    expect(() => guardEmptyState(SRC)).not.toThrow()
    expect(noEmptyText).not.toBe(SRC)
    expect(() => guardEmptyState(noEmptyText)).toThrow(/空表单文案被改/)
  })
})
