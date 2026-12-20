// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批详情页「转办」动作接线（t418）行为断言（t719）。
 *
 * 后端真实实现：`POST /task/{id}/transfer/{person}`（processing routes.rs:61 →
 * lib.rs task_transfer）：会话门 + 行锁 + `u4_require_actor` 归属门 + 状态守卫
 * （只允许 active/pending/processing，否则 400「task status is …，无法转办」）
 * + 更新 x_task.person + 写 x_record(type=transfer) + 返回 {id,newPerson}。
 *
 * 真挂载 ApprovalTaskDetail，只 mock `@oa4rust/sdk` 的 api 传输层（门面真实执行，
 * 因此断言的请求路径就是生产路径）、`@oa4rust/sdk/vue` 会话、vue-query、vue-router。
 * 原 4 条源码断言映射：
 * - 门面端点 → 确认后真实 POST 路径逐字断言；
 * - 入口/防重复/可办理守卫 → 面板默认收起、按钮在途只发一次、不可办理时审批不发请求；
 * - 失败回显 + 成功刷新 → [role=alert] 服务端原文、三类 invalidateQueries；
 * - 目标人为空不发请求 → 空选时点提交不弹确认框也不发请求。
 */
// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, defineComponent, h, nextTick, type PropType } from 'vue'

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  session: { user: { unique: 'u-me', roles: ['staff'] as string[] } } as any,
  personDetail: { name: '当前处理人' } as Record<string, unknown>,
  searchRows: [] as Array<Record<string, unknown>>,
  posts: [] as Array<{ path: string; body: unknown }>,
  transferDelayMs: 0,
  transferReject: false,
  invalidatedKeys: [] as unknown[],
  pushed: [] as string[],
}))

vi.mock('@oa4rust/sdk/vue', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@oa4rust/sdk/vue')>()
  return { ...actual, useSession: () => ({ state: H.session }) }
})

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (_path: string) => Promise.resolve({ type: 'success', data: H.detail }),
    post: async (path: string, body?: unknown) => {
      H.posts.push({ path, body })
      if (path.includes('/transfer/')) {
        if (H.transferDelayMs) await new Promise((r) => setTimeout(r, H.transferDelayMs))
        if (H.transferReject) throw new Error('服务端原文：无权转办')
        return { type: 'success', data: { toPerson: path.split('/transfer/')[1] } }
      }
      if (path.startsWith('/organization/assemble/control/person/list/filter/')) {
        return { type: 'success', data: { data: H.searchRows } }
      }
      if (path.startsWith('/person/detail/')) {
        return { type: 'success', data: { data: H.personDetail } }
      }
      return { type: 'success', data: {} }
    },
    put: (_path: string, _body?: unknown) => Promise.resolve({ type: 'success', data: {} }),
    delete: (_path: string) => Promise.resolve({ type: 'success', data: {} }),
  },
  ApiError: class ApiError extends Error { status = 0 },
  extractErrorMessage: (response: any) => response?.message ?? '',
}))

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  return {
    useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
      const data = ref(null as unknown)
      const error = ref(null as unknown)
      const isLoading = ref(true)
      const isError = ref(false)
      Promise.resolve()
        .then(() => opts.queryFn())
        .then((v: unknown) => { data.value = v })
        .catch((e: unknown) => { error.value = e; isError.value = true })
        .finally(() => { isLoading.value = false })
      return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
    },
    useQueryClient: () => ({
      invalidateQueries: (opts: { queryKey: unknown }) => {
        H.invalidatedKeys.push(opts.queryKey)
        return Promise.resolve()
      },
    }),
  }
})

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-1' }, query: {} }),
  useRouter: () => ({
    options: { history: { state: { back: '/approval/todo' } } },
    push: (target: string) => H.pushed.push(target),
  }),
}))

const BASE_DETAIL = {
  id: 'task-1',
  title: '报销审批',
  activity: 'start',
  person: 'person-current',
  creator: 'person-initiator',
  task_status: 'active',
}

function reset(): void {
  H.detail = { ...BASE_DETAIL }
  H.session = { user: { unique: 'u-me', roles: ['staff'] } }
  H.personDetail = { name: '当前处理人' }
  H.searchRows = [{ id: 'person-target', name: '张三' }]
  H.posts = []
  H.transferDelayMs = 0
  H.transferReject = false
  H.invalidatedKeys = []
  H.pushed = []
}

beforeEach(() => {
  reset()
  document.body.innerHTML = ''
})

async function flush(ms = 0): Promise<void> {
  await new Promise((r) => setTimeout(r, ms))
  await nextTick()
  await new Promise((r) => setTimeout(r, 0))
  await nextTick()
}

function buttonByText(host: HTMLElement, text: string): HTMLButtonElement | undefined {
  return [...host.querySelectorAll('button')].find((b) => b.textContent?.includes(text)) as
    | HTMLButtonElement
    | undefined
}

function transferPosts(): Array<{ path: string; body: unknown }> {
  return H.posts.filter((p) => p.path.includes('/transfer/'))
}

async function mount() {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component(
    'RouterLink',
    defineComponent({
      props: {
        to: {
          type: [String, Object] as PropType<string | Record<string, unknown>>,
          required: true,
        },
      },
      setup(props, { slots }) {
        const href =
          typeof props.to === 'string' ? props.to : String((props.to as { path?: string }).path ?? '')
        return () => h('a', { href }, slots.default?.())
      },
    }),
  )
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

/** 打开转办面板并从真实目录搜索里选人。 */
async function openAndPick(host: HTMLElement, keyword = '张'): Promise<void> {
  const toggle = buttonByText(host, '指派/转办')
  if (!toggle) throw new Error('未找到「指派/转办」入口')
  toggle.click()
  await flush()
  const input = host.querySelector('.search-input') as HTMLInputElement
  input.value = keyword
  input.dispatchEvent(new Event('input'))
  host.querySelector('form.search-row')!.dispatchEvent(new Event('submit', { cancelable: true }))
  await flush()
  const item = host.querySelector('.result-item') as HTMLButtonElement
  if (!item) throw new Error('目录搜索无结果项')
  item.click()
  await flush()
}

describe('审批详情页转办', () => {
  it('门面走真实端点 POST /task/{id}/transfer/{person}', async () => {
    const { host, unmount } = await mount()
    await openAndPick(host)
    buttonByText(host, '提交指派')!.click()
    await flush()
    const confirm = buttonByText(host.querySelector('.o2-dialog') as HTMLElement, '确认指派')
    expect(confirm, '应有二次确认').toBeTruthy()
    confirm!.click()
    await flush()
    expect(transferPosts().map((p) => p.path)).toEqual(['/task/task-1/transfer/person-target'])
    unmount()
  })

  it('有转办入口（面板默认收起），且防重复提交', async () => {
    H.transferDelayMs = 200
    const { host, unmount } = await mount()
    expect(host.querySelector('[data-testid="task-transfer"]')).toBeNull()
    await openAndPick(host)
    expect(host.querySelector('[data-testid="task-transfer"]')).not.toBeNull()
    buttonByText(host, '提交指派')!.click()
    await flush()
    const confirm = buttonByText(host.querySelector('.o2-dialog') as HTMLElement, '确认指派')!
    confirm.click()
    confirm.click()
    await flush(250)
    expect(transferPosts()).toHaveLength(1)
    unmount()
  })

  it('不可办理时审批动作不发请求（可办理守卫）', async () => {
    H.detail = { ...BASE_DETAIL, task_status: 'completed', creator: 'u-me' }
    const { host, unmount } = await mount()
    expect(host.querySelector('[data-testid="approval-blocked-reason"]')).not.toBeNull()
    buttonByText(host, '审批通过')!.click()
    await flush()
    expect(H.posts.filter((p) => p.path.includes('/complete'))).toHaveLength(0)
    unmount()
  })

  it('失败回显服务端原文（describeFailure），成功后刷新详情与待办', async () => {
    H.transferReject = true
    const failed = await mount()
    await openAndPick(failed.host)
    buttonByText(failed.host, '提交指派')!.click()
    await flush()
    buttonByText(failed.host.querySelector('.o2-dialog') as HTMLElement, '确认指派')!.click()
    await flush()
    const alert = failed.host.querySelector('[role="alert"]')
    expect(alert?.textContent ?? '').toContain('转办失败：服务端原文：无权转办')
    failed.unmount()

    reset()
    const ok = await mount()
    await openAndPick(ok.host)
    buttonByText(ok.host, '提交指派')!.click()
    await flush()
    buttonByText(ok.host.querySelector('.o2-dialog') as HTMLElement, '确认指派')!.click()
    await flush()
    expect(H.invalidatedKeys).toContainEqual(['r5', 'approval', 'detail', 'task-1'])
    expect(H.invalidatedKeys).toContainEqual(['r4', 'approval', 'todo'])
    expect(H.invalidatedKeys).toContainEqual(['r14', 'workbench', 'todo'])
    expect(ok.host.textContent ?? '').toContain('已指派/转办给 person-target')
    ok.unmount()
  })

  it('目标人为空时不发请求', async () => {
    const { host, unmount } = await mount()
    buttonByText(host, '指派/转办')!.click()
    await flush()
    buttonByText(host, '提交指派')!.click()
    await flush()
    expect(host.querySelector('.o2-dialog')).toBeNull()
    expect(transferPosts()).toHaveLength(0)
    unmount()
  })
})
