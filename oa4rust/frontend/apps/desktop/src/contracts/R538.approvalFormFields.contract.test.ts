// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R538（t166）：审批详情「结构化表单」区展示 t165 回带的 formData。
 *
 * - 字段标签走 utils/formFieldLabels.ts（中文字典唯一来源），未登记键原样显示；
 * - 值来自 formValues（可编辑 input），布尔/数字 String()，null 与空串显示为空；
 * - 对象/数组值继续被排除；空表单保留诚实空态原文案；
 * - 回写调用 saveFormData(:253) 与 formValues watch 逐字保留。
 * 反证（必须判红）：① 标签改回直接返回 key；② 空态改成「未填写表单」；③ 删掉 saveFormData 调用。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
import { formFieldLabel } from '../utils/formFieldLabels'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const H = vi.hoisted(() => ({ detail: {} as Record<string, unknown> }))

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
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
  },
  ApiError: class ApiError extends Error { status = 0 },
  extractErrorMessage: (response: any) => response?.message ?? '',
}))

// t441：视图新增 useSession（指派/转办可见性），这里给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-r538', roles: [] } } }),
}))

const VIEW = resolve(import.meta.dirname, '../views/ApprovalTaskDetail.vue')
const SRC = readFileSync(VIEW, 'utf8')
const EMPTY_TEXT = '该任务暂无结构化表单字段，审批动作仍可提交处理意见。'
const SAVE_LINE = "if (Object.keys(formValues).length) requireSuccess(await approvalTaskService.saveFormData(workId.value, { ...formValues }))"

/** 正向守卫：标签必须经 formFieldLabel，不得直接返回 key。 */
function guardLabels(src: string): void {
  if (!src.includes('label: formFieldLabel(key)')) throw new Error('表单字段标签未走 formFieldLabel')
}
/** 正向守卫：空态文案必须保留原文。 */
function guardEmptyState(src: string): void {
  if (!src.includes(EMPTY_TEXT)) throw new Error('空态文案被改')
}
/** 正向守卫：回写调用与 watch 必须保留。 */
function guardSaveFormData(src: string): void {
  if (!src.includes(SAVE_LINE)) throw new Error('saveFormData 回写调用缺失')
  if (!src.includes('watch(formFields, (fields) => {')) throw new Error('formValues watch 缺失')
  if (!src.includes('if (!(field.key in formValues))')) throw new Error('watch 的初始值逻辑被改')
}

const identityLabel = SRC.replace('label: formFieldLabel(key)', 'label: key')
const noEmptyText = SRC.replace(EMPTY_TEXT, '未填写表单')
const noSave = SRC.replace(SAVE_LINE, '')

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

beforeEach(() => { H.detail = {} })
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
    expect(identityLabel === SRC, '变异未命中').toBe(false)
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

  it('⑤源码：回写调用 :253 与 formValues watch 逐字保留', () => {
    expect(normSrc(SRC)).toContain(SAVE_LINE)
    expect(normSrc(SRC)).toContain(normSrc('approvalTaskService.saveFormData'))
    expect(() => guardSaveFormData(SRC)).not.toThrow()
    expect(normSrc(SRC)).toContain(normSrc('v-model="formValues[field.key]"'))
  })
})

describe('R538 变异反证', () => {
  it('⑥标签改回直接返回 key → 判红', () => {
    expect(() => guardLabels(SRC)).not.toThrow()
    expect(identityLabel).not.toBe(SRC)
    expect(() => guardLabels(identityLabel)).toThrow(/表单字段标签未走 formFieldLabel/)
    const identity = (key: string): string => key
    expect(identity('reason')).toBe('reason')
    expect(identity('reason')).not.toBe(formFieldLabel('reason'))
  })

  it('⑦空态改成「未填写表单」→ 判红', () => {
    expect(() => guardEmptyState(SRC)).not.toThrow()
    expect(noEmptyText).not.toBe(SRC)
    expect(() => guardEmptyState(noEmptyText)).toThrow(/空态文案被改/)
  })

  it('⑧删掉 saveFormData 调用 → 判红', () => {
    expect(() => guardSaveFormData(SRC)).not.toThrow()
    expect(noSave).not.toBe(SRC)
    expect(() => guardSaveFormData(noSave)).toThrow(/saveFormData 回写调用缺失/)
  })
})
