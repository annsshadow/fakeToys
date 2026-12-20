// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R538（t166）：审批详情「结构化表单」区展示 t165 回带的 formData。
 *
 * - 字段标签走 utils/formFieldLabels.ts（中文字典唯一来源），未登记键原样显示；
 * - 值来自 formValues（可编辑 input），布尔/数字 String()，null 与空串显示为空；
 * - 对象/数组值继续被排除；空表单保留诚实空态原文案；
 * t713：原 ⑤–⑧ 是源码字符串断言，现改为真挂载行为断言：
 * - ⑤/⑧ saveFormData 回写 → ⑨ 运行时：改字段后点「审批通过」，断言先 POST complete、
 *   再把脏字段 PUT 到 /processplatform/service/processing/data/work/{workId} 并跳转；
 * - ⑥ 标签必须走 formFieldLabel → ②（若直接返回 key，input[aria-label] 会是 key 而非「事由」）；
 * - ⑦ 空态原文 → ④（文案被改则 toContain 失败）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
import { formFieldLabel } from '../utils/formFieldLabels'


const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  pushed: [] as string[],
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-1' }, query: {} }),
  useRouter: () => ({ push: (to: string) => { H.pushed.push(to) } }),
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
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      return Promise.resolve({ type: 'success', data: H.detail })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ verb: 'post', path, body })
      return Promise.resolve({ type: 'success', data: {} })
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ verb: 'put', path, body })
      return Promise.resolve({ type: 'success', data: {} })
    },
    delete: (path: string) => {
      H.calls.push({ verb: 'delete', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
  },
  ApiError: class ApiError extends Error { status = 0 },
  extractErrorMessage: (response: any) => response?.message ?? '',
}))

// t441：视图新增 useSession（指派/转办可见性），这里给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-r538', roles: [] } } }),
}))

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
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
function inputByLabel(host: HTMLElement, label: string): HTMLInputElement | null {
  return host.querySelector('input[aria-label="' + label + '"]') as HTMLInputElement | null
}

beforeEach(() => {
  H.detail = {}
  H.calls.length = 0
  H.pushed.length = 0
})
afterEach(() => { document.body.innerHTML = '' })

describe('R538 审批表单字段可读：正向', () => {
  it('①formFieldLabel 覆盖 8 个常见键，未知键原样，空键为空', () => {
    const expected: Record<string, string> = {
      reason: '事由', days: '天数', comment: '备注', amount: '金额',
      title: '标题', remark: '说明', startDate: '开始日期', endDate: '结束日期',
    }
    for (const [key, label] of Object.entries(expected)) expect(formFieldLabel(key), key).toBe(label)
    expect(formFieldLabel('Reason'), '大小写不敏感').toBe('事由')
    expect(formFieldLabel('customKey'), '未知键必须原样').toBe('customKey')
    expect(formFieldLabel('')).toBe('')
  })

  it('②运行时：中文标签进 DOM，值与可编辑输入框可读，null/空串显示为空', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: '差旅报销', days: 2, agreed: true, empty: '', nil: null } }
    const { host, app } = await mountView()
    expect(inputByLabel(host, '事由')?.value).toBe('差旅报销')
    expect(inputByLabel(host, '天数')?.value).toBe('2')
    expect(inputByLabel(host, 'agreed')?.value, '布尔值走 String()').toBe('true')
    expect(inputByLabel(host, 'empty')?.value).toBe('')
    expect(inputByLabel(host, 'nil')?.value, 'null 不写成字面量').toBe('')
    const reason = inputByLabel(host, '事由')
    expect(reason?.disabled, '输入框必须可编辑').toBe(false)
    expect(reason?.hasAttribute('readonly')).toBe(false)
    app.unmount()
  })

  it('③运行时：未知键原样作标签；对象/数组值仍被排除', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { customKey: 'x', nested: { a: 1 }, list: [1, 2] } }
    const { host, app } = await mountView()
    expect(inputByLabel(host, 'customKey')?.value).toBe('x')
    expect(host.querySelectorAll('input')).toHaveLength(1)
    app.unmount()
  })

  it('④运行时：空对象与字段全被过滤都保留诚实空态原文', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: {} }
    const first = await mountView()
    expect(first.host.textContent).toContain(EMPTY_TEXT)
    first.app.unmount(); first.host.remove()

    H.detail = { task_status: 'active', work: 'work-1', formData: { nested: { a: 1 }, list: [1, 2] } }
    const second = await mountView()
    expect(second.host.querySelectorAll('input')).toHaveLength(0)
    expect(second.host.textContent).toContain(EMPTY_TEXT)
    second.app.unmount()
  })

  it('⑨运行时：改动表单字段后审批通过 → 先 complete 再把脏字段 PUT 回写并跳转', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: '差旅报销' } }
    const { host, app } = await mountView()
    const input = inputByLabel(host, '事由')
    expect(input?.value).toBe('差旅报销')
    if (!input) throw new Error('未找到事由输入框')
    input.value = '改后的事由'
    input.dispatchEvent(new Event('input'))
    const approve = Array.from(host.querySelectorAll('button')).find((b) => (b.textContent ?? '').includes('审批通过')) as HTMLButtonElement
    approve.click()
    for (let i = 0; i < 200; i++) { await Promise.resolve(); await nextTick() }
    expect(H.calls).toContainEqual({ verb: 'post', path: '/task/task-1/complete', body: { opinion: '' } })
    expect(H.calls).toContainEqual({ verb: 'put', path: '/processplatform/service/processing/data/work/work-1', body: { reason: '改后的事由' } })
    expect(H.pushed, '提交后必须离开详情页').toContain('/approval/todo')
    app.unmount()
  })
})
