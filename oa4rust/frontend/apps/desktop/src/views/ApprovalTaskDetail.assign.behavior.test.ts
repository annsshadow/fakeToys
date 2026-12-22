// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t441 指派/转办的行为断言（t695）：
 * 真挂载 ApprovalTaskDetail，mock 门面与 vue-query（照 R613/R91/R487 先例）。
 *
 * 覆盖原 ApprovalTaskDetail.assign.contract.test.ts 的 24 条源码断言：
 * 可见性按角色、当前处理人展示、目录选人并过滤自己/当前处理人、
 * 二次确认后才提交真实端点、busy 防重、成功后刷新、失败透传原文。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, defineComponent, h, nextTick, type PropType } from 'vue'

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  session: { user: { unique: 'u-me', roles: ['staff'] as string[] } } as any,
  personDetail: { name: '' } as Record<string, unknown>,
  personDetailCalls: [] as string[],
  searchRows: [] as Array<Record<string, unknown>>,
  searchCalls: [] as Array<{ payload: unknown; page: number; size: number }>,
  transferCalls: [] as string[],
  transferDelayMs: 0,
  transferReject: false,
  invalidatedKeys: [] as unknown[],
  pushed: [] as string[],
}))

vi.mock('@oa4rust/sdk/vue', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@oa4rust/sdk/vue')>()
  return { ...actual, useSession: () => ({ state: H.session }) }
})

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  approvalTaskService: {
    getTaskDetail: vi.fn(async () => ({ type: 'success', data: H.detail })),
    listAttachments: vi.fn(async () => ({ type: 'success', data: [] })),
    listFlowLog: vi.fn(async () => ({ type: 'success', data: [] })),
    transferTask: vi.fn(async (taskId: string, person: string) => {
      H.transferCalls.push(`${taskId}:${person}`)
      if (H.transferDelayMs) await new Promise((r) => setTimeout(r, H.transferDelayMs))
      if (H.transferReject) throw new Error('服务端原文：无权转办')
      return { type: 'success', data: { toPerson: person } }
    }),
    approveTask: vi.fn(async () => ({ type: 'success', data: {} })),
    rejectTask: vi.fn(async () => ({ type: 'success', data: {} })),
    rollbackTask: vi.fn(async () => ({ type: 'success', data: {} })),
    saveFormData: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  orgPersonService: {
    getPersonDetail: vi.fn(async (id: string) => {
      H.personDetailCalls.push(id)
      return { type: 'success', data: H.personDetail }
    }),
    searchPeople: vi.fn(async (payload: unknown, page: number, size: number) => {
      H.searchCalls.push({ payload, page, size })
      return { type: 'success', data: H.searchRows }
    }),
  },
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
        .then((v: unknown) => {
          data.value = v
        })
        .catch((e: unknown) => {
          error.value = e
          isError.value = true
        })
        .finally(() => {
          isLoading.value = false
        })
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
  H.personDetail = { name: '' }
  H.personDetailCalls = []
  H.searchRows = []
  H.searchCalls = []
  H.transferCalls = []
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
  return [...host.querySelectorAll('button')].find((b) =>
    b.textContent?.includes(text),
  ) as HTMLButtonElement | undefined
}

async function mount() {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  // router-link 由路由插件提供；本文件只 mock useRoute/useRouter，补一个最小组件避免解析告警。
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

/** 打开面板并选好目标人（走真实的目录搜索 UI）。 */
async function selectTarget(host: HTMLElement, target: Record<string, unknown>): Promise<void> {
  buttonByText(host, '指派/转办')!.click()
  await flush()
  H.searchRows = [target]
  const input = host.querySelector('.search-input') as HTMLInputElement
  input.value = String(target.name ?? '')
  input.dispatchEvent(new Event('input'))
  host.querySelector('form.search-row')!.dispatchEvent(new Event('submit', { cancelable: true }))
  await flush()
  ;(host.querySelector('.result-item') as HTMLButtonElement).click()
  await nextTick()
}

describe('t441 指派/转办（行为）', () => {
  it('①可见性按角色：可办理时可见；不可办理时仅 admin 或发起人可见', async () => {
    H.detail = { ...BASE_DETAIL, task_status: 'active' }
    let m = await mount()
    expect(m.host.querySelector('[data-testid="transfer-current-person"]')).not.toBeNull()
    m.unmount()

    H.detail = { ...BASE_DETAIL, task_status: 'completed', creator: 'someone-else' }
    m = await mount()
    expect(m.host.querySelector('[data-testid="transfer-current-person"]')).toBeNull()
    m.unmount()

    H.session = { user: { unique: 'u-me', roles: ['admin'] } }
    m = await mount()
    expect(m.host.querySelector('[data-testid="transfer-current-person"]')).not.toBeNull()
    m.unmount()

    H.session = { user: { unique: 'u-me', roles: ['staff'] } }
    H.detail = { ...BASE_DETAIL, task_status: 'completed', creator: 'u-me' }
    m = await mount()
    expect(m.host.querySelector('[data-testid="transfer-current-person"]')).not.toBeNull()
    m.unmount()
  })

  it('①当前处理人姓名复用组织人员详情端点展示', async () => {
    H.personDetail = { name: '张三' }
    const { host, unmount } = await mount()
    buttonByText(host, '指派/转办')!.click()
    await flush()
    expect(H.personDetailCalls).toEqual(['person-current'])
    expect(host.querySelector('[data-testid="transfer-current-person"]')?.textContent).toContain('张三')
    unmount()
  })

  it('②目标人从人员目录搜索，过滤自己与当前处理人', async () => {
    H.searchRows = [
      { id: 'u-me', name: '我' },
      { id: 'person-current', name: '当前处理人' },
      { id: 'person-other', name: '李四' },
    ]
    const { host, unmount } = await mount()
    buttonByText(host, '指派/转办')!.click()
    await flush()
    const input = host.querySelector('.search-input') as HTMLInputElement
    input.value = '李'
    input.dispatchEvent(new Event('input'))
    host.querySelector('form.search-row')!.dispatchEvent(new Event('submit', { cancelable: true }))
    await flush()

    expect(H.searchCalls).toHaveLength(1)
    expect(H.searchCalls[0]).toEqual({ payload: { name: '李' }, page: 1, size: 20 })
    const items = [...host.querySelectorAll('.result-item')]
    expect(items).toHaveLength(1)
    expect(items[0]?.textContent).toContain('李四')
    unmount()
  })

  it('②提交需二次确认，确认后调用转办端点并刷新三类查询', async () => {
    const { host, unmount } = await mount()
    await selectTarget(host, { id: 'person-other', name: '李四' })
    buttonByText(host, '提交指派')!.click()
    await nextTick()

    const dialog = host.querySelector('.o2-dialog') as HTMLElement
    expect(dialog).not.toBeNull()
    expect(dialog.getAttribute('aria-label')).toBe('确认指派/转办')
    expect(dialog.textContent).toContain('李四')
    expect(dialog.textContent).toContain('person-other')
    expect(H.transferCalls).toEqual([])

    buttonByText(dialog, '确认指派')!.click()
    await flush()

    expect(H.transferCalls).toEqual(['task-1:person-other'])
    expect(host.textContent).toContain('已指派/转办给 person-other')
    expect(H.invalidatedKeys).toEqual([
      ['r5', 'approval', 'detail', 'task-1'],
      ['r4', 'approval', 'todo'],
      ['r14', 'workbench', 'todo'],
    ])
    unmount()
  })

  it('②转办请求在途时重复确认只发一次', async () => {
    H.transferDelayMs = 80
    const { host, unmount } = await mount()
    await selectTarget(host, { id: 'person-other', name: '李四' })
    buttonByText(host, '提交指派')!.click()
    await nextTick()
    const confirm = buttonByText(host.querySelector('.o2-dialog') as HTMLElement, '确认指派')!
    confirm.click()
    confirm.click()
    await flush(150)
    expect(H.transferCalls).toHaveLength(1)
    unmount()
  })

  it('③失败透传服务端原文，且可再次发起', async () => {
    H.transferReject = true
    const { host, unmount } = await mount()
    await selectTarget(host, { id: 'person-other', name: '李四' })
    buttonByText(host, '提交指派')!.click()
    await nextTick()
    buttonByText(host.querySelector('.o2-dialog') as HTMLElement, '确认指派')!.click()
    await flush()

    expect(host.textContent).toContain('转办失败：服务端原文：无权转办')
    expect(host.querySelector('.o2-dialog')).toBeNull()

    buttonByText(host, '提交指派')!.click()
    await nextTick()
    expect(host.querySelector('.o2-dialog')).not.toBeNull()
    unmount()
  })
})
