// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R2 门面接线行为断言（t1017）。
 *
 * 背景：`packages/apis/src/domainFacades.contract.test.ts` 原先用 readFileSync 读
 * WorkbenchToday.vue / StartedWorkView.vue 源码并断言字符串，属纯源码文本断言。
 * 这里改为真挂载两个视图、mock 门面，断言视图确实经门面取数（门面端点与动词由
 * 同目录 contract 的调用级用例覆盖）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick } from 'vue'
import { ref } from 'vue'

const H = vi.hoisted(() => ({
  workbench: [] as string[],
  approval: [] as string[],
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  workbenchService: {
    listMyTodos: vi.fn(async (page: number, size: number) => {
      H.workbench.push(`listMyTodos:${page}:${size}`)
      return { data: { data: [], count: 0 } }
    }),
    unreadCount: vi.fn(async () => {
      H.workbench.push('unreadCount')
      return { data: { count: 0 } }
    }),
    noticeUnreadCount: vi.fn(async () => {
      H.workbench.push('noticeUnreadCount')
      return { data: { count: 0 } }
    }),
    listRecentMessages: vi.fn(async (n: number) => {
      H.workbench.push(`listRecentMessages:${n}`)
      return { data: { data: [] } }
    }),
    listNotice: vi.fn(async (page: number, size: number) => {
      H.workbench.push(`listNotice:${page}:${size}`)
      return { data: [], count: 0 }
    }),
  },
  approvalTaskService: {
    listStarted: vi.fn(async () => {
      H.approval.push('listStarted')
      return { data: { data: [], count: 0 } }
    }),
    listTaskByWork: vi.fn(async () => ({ data: [] })),
    retractTasks: vi.fn(async () => ({})),
    terminateWork: vi.fn(async () => ({})),
    urgeTask: vi.fn(async () => ({})),
    addCcPersons: vi.fn(async () => ({})),
  },
  contentCenterService: {
    listForReview: vi.fn(async () => ({ data: { data: [] } })),
  },
  orgPersonService: {
    getPersonDetail: vi.fn(async () => ({})),
    searchPeople: vi.fn(async () => ({ data: [] })),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRouter: () => ({ push: () => {} }),
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { name: '员工', roles: [] } } }),
}))

async function flush(): Promise<void> {
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountView(view: unknown): Promise<{ host: HTMLElement; unmount: () => void }> {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(view as never)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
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

describe('R2 门面接线行为：视图经门面取数', () => {
  beforeEach(() => {
    H.workbench.length = 0
    H.approval.length = 0
  })

  it('WorkbenchToday 经 workbenchService/approvalTaskService 取数（非直连端点）', async () => {
    const { default: View } = await import('./WorkbenchToday.vue')
    const { host, unmount } = await mountView(View)
    expect(host.querySelector('[data-testid="workbench-today-view"]')).not.toBeNull()
    expect(H.workbench).toContain('listMyTodos:1:20')
    expect(H.workbench).toContain('noticeUnreadCount')
    expect(H.workbench).toContain('listNotice:1:5')
    expect(H.approval).toContain('listStarted')
    unmount()
  })

  it('StartedWorkView 经 approvalTaskService.listStarted 取数（非直连端点）', async () => {
    const { default: View } = await import('./StartedWorkView.vue')
    const { unmount } = await mountView(View)
    expect(H.approval).toContain('listStarted')
    unmount()
  })
})
