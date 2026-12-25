// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 终止（我发起的审批）：接**真实**后端动作 `POST /work/{id}/terminate`。
 *
 * 语义核对：
 * - `processplatform_service_processing/src/routes.rs:52` 注册
 *   `POST /work/{id}/terminate` → `work_v2_id_terminate`（lib.rs：会话门 + `u4_require_actor(creator)`
 *   + `work_actions` 状态机 + 同事务写 `x_work.work_status=terminated` 与 `x_record`）；
 * - surface 的 `POST /work/v2/{id}/terminate`（work.rs:1216）只 SELECT、无权限门、无状态变更，是空壳，**不得**使用。
 *
 * 反证（必须判红）：删掉「终止」按钮、把端点写回 v2 空壳、或吞掉服务端错误文案。
 */
// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  works: [] as Record<string, unknown>[],
  post: vi.fn(),
  invalidated: [] as unknown[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.includes('/processplatform/service/processing/get/')) {
        return Promise.resolve({ data: { tasks: [] }, type: 'success', message: '' })
      }
      if (path.includes('/work/list/my/paging/')) {
        return Promise.resolve({ data: H.works, type: 'success', message: '' })
      }
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: (path: string, body?: unknown) => H.post(path, body),
    put: () => Promise.resolve({ data: {}, type: 'success', message: '' }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQueryClient: () => ({
    invalidateQueries: (arg: unknown) => {
      H.invalidated.push(arg)
      return Promise.resolve()
    },
  }),
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    Promise.resolve(opts.queryFn?.())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
      })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
}))

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./StartedWorkView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 80; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

async function settle(host: HTMLElement, n = 200): Promise<void> {
  void host
  for (let i = 0; i < n; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

function rowList(host: HTMLElement): HTMLElement[] {
  return Array.from(host.querySelectorAll('[data-testid="started-work-row"]')) as HTMLElement[]
}

function buttonByText(root: ParentNode, label: string): HTMLButtonElement | null {
  return (
    (Array.from(root.querySelectorAll('button')).find((b) => b.textContent?.trim() === label) as
      | HTMLButtonElement
      | undefined) ?? null
  )
}

function terminateStatus(host: HTMLElement): string {
  return (host.querySelector('[data-testid="started-work-terminate-status"]')?.textContent ?? '').trim()
}

function terminateCalls(): Array<[string, unknown]> {
  return H.post.mock.calls.filter(([p]) => String(p).includes('terminate')) as Array<[string, unknown]>
}

beforeEach(() => {
  H.works = [
    { id: 'work-1', title: '待处理事项', workStatus: 'pending' },
    { id: 'work-done', title: '已完成事项', workStatus: 'completed' },
    { id: 'work-terminated', title: '已终止事项', workStatus: 'terminated' },
  ]
  H.post.mockReset()
  H.invalidated = []
  // 「我发起」列表走 GET（t282 起规范形状）；POST 仅终止返回服务端确认。
  H.post.mockImplementation((path: string) =>
    String(path).includes('terminate')
      ? Promise.resolve({ data: { id: 'work-1', workStatus: 'terminated' }, type: 'success', message: '' })
      : Promise.resolve({ data: H.works, type: 'success', message: '' }),
  )
})

describe('终止：只接真实的 POST /work/{id}/terminate', () => {
  it('① 未完成行有可点的「终止」；已完成/已终止（终态只读）行禁用并给出原因', async () => {
    const { host, app } = await mountView()
    await settle(host)
    const rows = rowList(host)
    const buttons = rows.map((r) => buttonByText(r, '终止'))
    expect(buttons.map((b) => b?.disabled)).toEqual([false, true, true])
    expect(buttons[0]?.getAttribute('title')).toBeNull()
    expect(buttons[1]?.getAttribute('title')).toBe('事项已结束，不能终止')
    expect(buttons[2]?.getAttribute('title')).toBe('事项已结束，不能终止')
    app.unmount()
    host.remove()
  })

  it('② 点击终止 → 确认 → 只发一次 POST /work/work-1/terminate', async () => {
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '终止')!.click()
    await settle(host)
    const dialog = host.querySelector('[role="dialog"]')!
    expect(dialog).not.toBeNull()
    buttonByText(dialog, '确认终止')!.click()
    await settle(host)
    const calls = terminateCalls()
    expect(calls).toHaveLength(1)
    expect(calls[0]![0]).toBe('/work/work-1/terminate')
    expect(calls[0]![1]).toBeUndefined()
    app.unmount()
    host.remove()
  })

  it('③ 服务端失败：原样回显文案，且不会自动发第二次', async () => {
    H.post.mockImplementation((path: string) =>
      String(path).includes('terminate')
        ? Promise.reject(new Error('当前 work 状态为 terminated，不可执行 terminate'))
        : Promise.resolve({ data: H.works, type: 'success', message: '' }),
    )
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '终止')!.click()
    await settle(host)
    buttonByText(host.querySelector('[role="dialog"]')!, '确认终止')!.click()
    await settle(host)
    expect(terminateStatus(host)).toContain('终止失败：当前 work 状态为 terminated，不可执行 terminate')
    expect(terminateCalls()).toHaveLength(1)
    app.unmount()
    host.remove()
  })

  it('④ 服务端成功：回显确认、该行变为终态（按钮禁用）并刷新我发起列表', async () => {
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '终止')!.click()
    await settle(host)
    buttonByText(host.querySelector('[role="dialog"]')!, '确认终止')!.click()
    await settle(host)
    expect(terminateStatus(host)).toContain('服务端已确认终止')
    expect(buttonByText(rowList(host)[0]!, '终止')?.disabled).toBe(true)
    expect(H.invalidated).toContainEqual({ queryKey: ['r9', 'approval', 'started'] })
    app.unmount()
    host.remove()
  })
})
