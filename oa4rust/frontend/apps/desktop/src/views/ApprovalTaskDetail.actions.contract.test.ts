// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批详情页动作面：只保留后端**真实**的 approve/reject。
 *
 * 语义核对见 docs/work/cross/notes/2026-12-19-013-approval-actions-batch1.md：
 * work/v2/{id}/retract|rollback|terminate|terminate/manage 四个 handler 是空壳
 * （只 SELECT、无权限门、无状态变更），给它们加按钮等于假交互；
 * 真实的 /work/v3/retract 是发起人侧动作，放在 StartedWorkView。
 *
 * t717：原 3 条源码文本断言改为 jsdom 真挂载行为断言：
 * - approve/reject 两钮走真实端点与 taskId + payload → 点击后断言请求；
 * - action-bar 恰好两个按钮、不引入空壳动作 → 断言 DOM 按钮集合；
 * - 错误经 describeFailure 回显服务端文案 → 让 complete 失败并断言 [role=alert]。
 */
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  pushed: [] as string[],
  postError: '',
  putError: '',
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
      if (H.postError) return Promise.reject(new Error(H.postError))
      return Promise.resolve({ type: 'success', data: {} })
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ verb: 'put', path, body })
      if (H.putError) return Promise.reject(new Error(H.putError))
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
  useSession: () => ({ state: { user: { unique: 'u-t717', roles: [] } } }),
}))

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
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function barButtons(host: HTMLElement): HTMLButtonElement[] {
  return Array.from(host.querySelectorAll('.action-bar button')) as HTMLButtonElement[]
}

function buttonByText(host: HTMLElement, text: string): HTMLButtonElement | undefined {
  return Array.from(host.querySelectorAll('button')).find((b) =>
    (b.textContent ?? '').includes(text),
  ) as HTMLButtonElement | undefined
}

async function clickBar(host: HTMLElement, text: string): Promise<void> {
  const button = barButtons(host).find((b) => (b.textContent ?? '').includes(text))
  if (!button) throw new Error('未找到动作按钮: ' + text)
  button.click()
  for (let i = 0; i < 120; i++) { await Promise.resolve(); await nextTick() }
}

beforeEach(() => {
  H.detail = { task_status: 'active', work: 'work-1' }
  H.calls.length = 0
  H.pushed.length = 0
  H.postError = ''
  H.putError = ''
})
afterEach(() => { document.body.innerHTML = '' })

describe('审批详情页动作面', () => {
  it('保留既有 approve/reject 两钮，且仍走 taskId + payload', async () => {
    const first = await mountView()
    await clickBar(first.host, '审批通过')
    expect(H.calls).toContainEqual({ verb: 'post', path: '/task/task-1/complete', body: { opinion: '' } })
    first.app.unmount()

    const second = await mountView()
    await clickBar(second.host, '驳回')
    expect(H.calls).toContainEqual({ verb: 'post', path: '/task/task-1/reject', body: { opinion: '' } })
    second.app.unmount()
  })

  it('action-bar 恰好两个按钮，不引入后端空壳动作（retract/rollback/terminate）', async () => {
    const { host, app } = await mountView()
    const buttons = barButtons(host)
    expect(buttons.map((b) => (b.textContent ?? '').trim())).toEqual(['驳回', '审批通过'])
    for (const shell of ['撤回', '退回', '终止']) {
      expect(buttons.some((b) => (b.textContent ?? '').includes(shell)), `action-bar 不应出现空壳动作 ${shell}`).toBe(false)
    }
    app.unmount()
  })

  it('错误仍经 describeFailure 回显服务端文案', async () => {
    H.postError = '权限不足'
    const { host, app } = await mountView()
    await clickBar(host, '审批通过')
    const alert = host.querySelector('[role="alert"]')
    expect(alert?.textContent ?? '').toContain('提交失败：权限不足')
    expect(H.pushed, '失败时不应离开详情页').toEqual([])
    app.unmount()
  })

  // t122 H1：审批已成功后保存失败，错误域必须与审批失败分开；重试只能保存，不能再次 POST complete。
  it('H1：审批成功后保存失败，不得再次审批；重试只保存表单', async () => {
    H.detail = { task_status: 'active', work: 'work-1', formData: { reason: 'old' } }
    H.putError = '保存被拒绝：服务端原文'
    const { host, app } = await mountView()
    const input = host.querySelector('.form-field input') as HTMLInputElement
    expect(input, '表单字段未渲染').not.toBeNull()
    input.value = 'new'
    input.dispatchEvent(new Event('input'))
    await nextTick()

    await clickBar(host, '审批通过')
    const completeCalls = () =>
      H.calls.filter((c) => c.verb === 'post' && c.path === '/task/task-1/complete')
    expect(completeCalls()).toHaveLength(1)
    expect(host.textContent).toContain('审批已完成，但表单数据保存失败')
    expect(
      barButtons(host).find((b) => (b.textContent ?? '').includes('审批通过'))?.disabled,
      '审批已提交后审批按钮必须禁用',
    ).toBe(true)
    const retry = buttonByText(host, '重试保存表单')
    expect(retry, '保存失败后必须提供只保存的重试入口').not.toBeUndefined()

    H.putError = ''
    retry!.click()
    for (let i = 0; i < 120; i++) { await Promise.resolve(); await nextTick() }
    expect(completeCalls(), '重试不得再次 POST complete').toHaveLength(1)
    expect(H.calls.filter((c) => c.verb === 'put')).toHaveLength(2)
    expect(H.pushed).toEqual(['/approval/todo'])
    app.unmount()
  })
})
