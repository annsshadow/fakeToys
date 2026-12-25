// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 撤回（我发起的审批）：只接**真实**后端动作 `POST /work/v3/retract`。
 *
 * 语义核对（docs/work/cross/notes/2026-12-19-013-approval-actions-batch1.md）：
 * `work/v2/{id}/retract|rollback|terminate|terminate/manage` 四个 handler 都是空壳
 * （只 SELECT 现有行、无权限门、无状态变更），给它们加按钮等于假交互；
 * 唯一有真实逻辑的是 `work_u2_v3_retract`（会话门 + 同 job 校验 + 已办持有校验 + 事务删除）。
 *
 * 反证（必须判红）：删掉「撤回」按钮、把端点写回 v2 空壳、或忽略服务端 400 文案。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  works: [] as Record<string, unknown>[],
  tasks: [] as Record<string, unknown>[],
  post: vi.fn(),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.includes('/processplatform/service/processing/get/')) {
        return Promise.resolve({ data: { tasks: H.tasks }, type: 'success', message: '' })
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
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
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

function retractStatus(host: HTMLElement): string {
  return (host.querySelector('[data-testid="started-work-retract-status"]')?.textContent ?? '').trim()
}

function retractCalls(): Array<[string, unknown]> {
  return H.post.mock.calls.filter(([p]) => String(p).includes('retract')) as Array<[string, unknown]>
}

beforeEach(() => {
  H.works = [
    { id: 'work-1', title: '待处理事项', workStatus: 'pending' },
    { id: 'work-done', title: '已完成事项', workStatus: 'completed' },
  ]
  H.tasks = [{ id: 'task-1' }, { id: 'task-2' }]
  H.post.mockReset()
  // 「我发起」列表走 GET（t282 起规范形状）；POST 仅撤回返回 retracted=2。
  H.post.mockImplementation((path: string) =>
    String(path).includes('/work/v3/retract')
      ? Promise.resolve({ data: { retracted: 2, job: 'work-1' }, type: 'success', message: '' })
      : Promise.resolve({ data: H.works, type: 'success', message: '' }),
  )
})

describe('撤回：只接真实的 /work/v3/retract', () => {
  it('① 未完成行有「撤回」按钮，已完成行禁用并给出原因', async () => {
    const { host, app } = await mountView()
    await settle(host)
    const rows = rowList(host)
    expect(buttonByText(rows[0]!, '撤回')).not.toBeNull()
    expect(buttonByText(rows[1]!, '撤回')?.disabled).toBe(true)
    app.unmount()
    host.remove()
  })

  it('② 点击撤回 → 确认 → POST /work/v3/retract，body 是 {retractTaskList:[task-1,task-2]}', async () => {
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '撤回')!.click()
    await settle(host)
    const dialog = host.querySelector('[role="dialog"]')!
    expect(dialog).not.toBeNull()
    buttonByText(dialog, '确认撤回')!.click()
    await settle(host)
    const calls = retractCalls()
    expect(calls).toHaveLength(1)
    expect(calls[0]![0]).toBe('/processplatform/assemble/surface/work/v3/retract')
    expect(calls[0]![1]).toEqual({ retractTaskList: ['task-1', 'task-2'] })
    expect(retractStatus(host)).toContain('服务端已确认撤回 2 条任务')
    app.unmount()
    host.remove()
  })

  it('③ 服务端 400 文案原样回显', async () => {
    H.post.mockImplementation((path: string) =>
      String(path).includes('/work/v3/retract')
        ? Promise.reject(new Error('taskCompleted not found'))
        : Promise.resolve({ data: H.works, type: 'success', message: '' }),
    )
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '撤回')!.click()
    await settle(host)
    buttonByText(host.querySelector('[role="dialog"]')!, '确认撤回')!.click()
    await settle(host)
    expect(retractStatus(host)).toContain('撤回失败：taskCompleted not found')
    app.unmount()
    host.remove()
  })

  it('④ 没有活动任务时不发撤回请求，并给出未确认提示', async () => {
    H.tasks = []
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '撤回')!.click()
    await settle(host)
    buttonByText(host.querySelector('[role="dialog"]')!, '确认撤回')!.click()
    await settle(host)
    expect(retractCalls()).toHaveLength(0)
    expect(retractStatus(host)).toContain('未找到可撤回的活动任务')
    app.unmount()
    host.remove()
  })

  it('⑤ 连点确认撤回只发一次撤回请求（防重）', async () => {
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '撤回')!.click()
    await settle(host)
    const confirm = buttonByText(host.querySelector('[role="dialog"]')!, '确认撤回')!
    // 同一 tick 内连点：DOM 还没重渲染，旧实现会重入并发两次请求。
    confirm.click()
    confirm.click()
    await settle(host)
    expect(retractCalls()).toHaveLength(1)
    app.unmount()
    host.remove()
  })

  it('⑥ 缺标识早退后 busy 必须复位，否则整页撤回永久锁死', async () => {
    // 第一行没有 id/workId：doRetract 校验失败早退。旧实现在校验前就置 busy，
    // 且早退在 try/finally 之外，之后所有撤回都会被 `if (retractBusy) return` 挡住。
    H.works = [
      { title: '无标识事项', workStatus: 'pending' },
      { id: 'work-1', title: '可撤回事项', workStatus: 'pending' },
    ]
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '撤回')!.click()
    await settle(host)
    buttonByText(host.querySelector('[role="dialog"]')!, '确认撤回')!.click()
    await settle(host)
    expect(retractStatus(host)).toContain('该事项缺少可撤回标识')
    buttonByText(rowList(host)[1]!, '撤回')!.click()
    await settle(host)
    buttonByText(host.querySelector('[role="dialog"]')!, '确认撤回')!.click()
    await settle(host)
    expect(retractCalls()).toHaveLength(1)
    expect(retractStatus(host)).toContain('服务端已确认撤回 2 条任务')
    app.unmount()
    host.remove()
  })
})
