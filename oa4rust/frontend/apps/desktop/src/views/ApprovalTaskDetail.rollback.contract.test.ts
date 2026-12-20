// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批详情「退回」动作接线契约（t474）。
 *
 * 后端：PUT /work/v2/{id}/rollback（processing routes.rs）→ work_v2_id_rollback_core：
 * 状态机守卫（终态 403）、当前任务办理人归属门（403）、回到上一节点重新审批并追加
 * x_record(return)（含退回人/原因/目标节点），历史审批与意见只增不删。
 *
 * t718：原 3 个 it 的源码文本断言改为 jsdom 真挂载行为断言：
 * - 门面走真实端点 PUT + body reason → 真点击退回全流程后断言 api.put 调用；
 * - 可办理态显示 / 必填原因 / 二次确认 → 断言 DOM、按钮 disabled 与确认拦截；
 * - busy 防重 / 失败回显服务端原文 / 成功后刷新跳转 → 失败与成功两条真路径断言。
 *
 * 本文件无内置 mutate 反证元测试；可证伪性由外部注入证明承担（note 113）。
 * 不可行为化的源码断言：无（门面签名/端点均通过真实 put 调用体现）。
 */
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  pushed: [] as string[],
  invalidated: [] as unknown[][],
  putError: '',
  putDeferred: false,
  resolvePut: null as null | (() => void),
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
  useQueryClient: () => ({
    invalidateQueries: (opts: any) => { H.invalidated.push(opts?.queryKey) },
  }),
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
      if (H.putError) return Promise.reject(new Error(H.putError))
      if (H.putDeferred) return new Promise((resolve) => { H.resolvePut = () => resolve({ type: 'success', data: {} }) })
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

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-t718', roles: [] } } }),
}))

async function flush(host: HTMLElement, n = 160): Promise<void> {
  for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() }
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) },
  })
  app.mount(host)
  await flush(host)
  return { host, app }
}

function buttons(host: HTMLElement): HTMLButtonElement[] {
  return Array.from(host.querySelectorAll('button')) as HTMLButtonElement[]
}

function buttonExact(host: HTMLElement, text: string): HTMLButtonElement | undefined {
  return buttons(host).find((b) => (b.textContent ?? '').trim() === text)
}

function buttonContains(host: HTMLElement, text: string): HTMLButtonElement | undefined {
  return buttons(host).find((b) => (b.textContent ?? '').includes(text))
}

async function clickExact(host: HTMLElement, text: string): Promise<void> {
  const btn = buttonExact(host, text)
  if (!btn) throw new Error('未找到按钮: ' + text)
  btn.click()
  await flush(host)
}

async function clickContains(host: HTMLElement, text: string): Promise<void> {
  const btn = buttonContains(host, text)
  if (!btn) throw new Error('未找到按钮: ' + text)
  btn.click()
  await flush(host)
}

function fillReason(host: HTMLElement, value: string): void {
  const ta = host.querySelector('#rollback-reason') as HTMLTextAreaElement
  if (!ta) throw new Error('未找到退回原因输入框')
  ta.value = value
  ta.dispatchEvent(new Event('input', { bubbles: true }))
}

async function openPanel(host: HTMLElement): Promise<void> {
  await clickExact(host, '退回')
}

beforeEach(() => {
  H.detail = { task_status: 'active', work: 'work-1', title: '测试任务' }
  H.calls.length = 0
  H.pushed.length = 0
  H.invalidated.length = 0
  H.putError = ''
  H.putDeferred = false
  H.resolvePut = null
})
afterEach(() => { document.body.innerHTML = '' })

describe('审批详情退回', () => {
  it('门面走真实端点 PUT /work/v2/{id}/rollback 且 body 带 reason', async () => {
    const { host, app } = await mountView()
    await openPanel(host)
    fillReason(host, '信息有误')
    await nextTick()
    await clickExact(host, '提交退回')
    await clickContains(host, '确认退回')
    expect(H.calls).toContainEqual({
      verb: 'put',
      path: '/processplatform/service/processing/work/v2/work-1/rollback',
      body: { reason: '信息有误' },
    })
    app.unmount()
  })

  it('只在可办理态显示，且有必填原因与二次确认', async () => {
    const first = await mountView()
    // 可办理态显示退回行
    expect(first.host.querySelector('[data-testid="task-rollback"]')).not.toBeNull()
    await openPanel(first.host)
    // 原因空白时「提交退回」禁用
    expect(buttonExact(first.host, '提交退回')?.disabled).toBe(true)
    fillReason(first.host, '   ')
    await nextTick()
    expect(buttonExact(first.host, '提交退回')?.disabled).toBe(true)
    fillReason(first.host, '信息有误')
    await nextTick()
    expect(buttonExact(first.host, '提交退回')?.disabled).toBe(false)
    // 二次确认：点「提交退回」只弹确认框，此时尚未发出 put
    await clickExact(first.host, '提交退回')
    expect(first.host.querySelector('[role="dialog"]')?.textContent ?? '').toContain('确认退回')
    expect(H.calls.some((c) => c.verb === 'put')).toBe(false)
    first.app.unmount()

    // 不可办理态不显示退回行
    H.detail = { task_status: 'completed', work: 'work-1', title: '测试任务' }
    const second = await mountView()
    expect(second.host.querySelector('[data-testid="task-rollback"]')).toBeNull()
    second.app.unmount()
  })

  it('失败回显服务端原文且不跳转', async () => {
    H.putError = '状态已终结，不可退回'
    const { host, app } = await mountView()
    await openPanel(host)
    fillReason(host, '信息有误')
    await nextTick()
    await clickExact(host, '提交退回')
    await clickContains(host, '确认退回')
    const alert = host.querySelector('[role="alert"]')
    expect(alert?.textContent ?? '').toContain('退回失败：状态已终结，不可退回')
    expect(H.pushed).toEqual([])
    app.unmount()
  })

  it('提交中 busy 防重，成功后刷新详情并跳转', async () => {
    H.putDeferred = true
    const { host, app } = await mountView()
    await openPanel(host)
    fillReason(host, '信息有误')
    await nextTick()
    await clickExact(host, '提交退回')
    await clickContains(host, '确认退回')
    // put 在途：submitting=true，「提交退回」禁用，重复点击不再发 put
    expect(buttonExact(host, '提交退回')?.disabled).toBe(true)
    const putCount = H.calls.filter((c) => c.verb === 'put').length
    await clickExact(host, '提交退回')
    expect(H.calls.filter((c) => c.verb === 'put').length).toBe(putCount)
    // 放通 put → 成功刷新 + 跳转
    H.resolvePut?.()
    await flush(host)
    expect(H.invalidated).toContainEqual(['r5', 'approval', 'detail', 'task-1'])
    expect(H.pushed).toEqual(['/approval/todo'])
    app.unmount()
  })
})
