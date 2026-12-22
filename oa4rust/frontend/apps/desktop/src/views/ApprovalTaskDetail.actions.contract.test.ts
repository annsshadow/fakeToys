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
})
