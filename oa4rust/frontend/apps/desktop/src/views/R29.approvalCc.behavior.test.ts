// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R29 行为断言：it1（三分区）+ it4（字段渲染与破折号兜底）+ it5（四态）+ it6（返回审批链接）。
 *
 * t682 起：三分区的 role/aria-label/顺序改为挂载后的 DOM 断言。
 * t688：query mock 从一开始就用 Vue 真 ref 驱动重渲染；queryFn 不再自动执行，由各用例显式
 * runQuery() 控制未决/失败/成功的时机，错误 rejection 都在用例内被捕获，不会污染其它用例。
 * it2/it3 仍保留在契约文件（main.ts 有副作用不可 import；门面源码不是可运行组件）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick } from 'vue'

interface QueryEntry {
  run: () => Promise<unknown>
  data: { value: any }
  error: { value: unknown }
  isLoading: { value: boolean }
}

const H = vi.hoisted(() => ({
  reads: [] as unknown[],
  readsError: null as Error | null,
  queries: [] as QueryEntry[],
  invalidations: 0,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => ({ data: {} })),
    post: vi.fn(async () => ({ data: {} })),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  approvalTaskService: {
    listMyReads: vi.fn(async () => {
      if (H.readsError) throw H.readsError
      return { type: 'success', data: H.reads, count: H.reads.length }
    }),
    listMyReadCompleted: vi.fn(async () => ({ type: 'success', data: [], count: 0 })),
    countMyReadCompleted: vi.fn(async () => ({ type: 'success', count: 0 })),
    markCcRead: vi.fn(async () => ({ type: 'success', data: { value: true } })),
  },
}))

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  return {
    useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
      const entry = {
        run: opts.queryFn,
        data: ref<any>(null),
        error: ref<unknown>(null),
        isLoading: ref(true),
      }
      H.queries.push(entry)
      return { data: entry.data, error: entry.error, isLoading: entry.isLoading, isError: ref(false), refetch: () => {} }
    },
    useQueryClient: () => ({
      invalidateQueries: () => {
        H.invalidations += 1
        return Promise.resolve()
      },
    }),
  }
})

/** 执行第 i 个查询的 queryFn（默认是待阅列表），把结果写进用例自己的 ref；失败也在这里被捕获。 */
async function runQuery(i = 0): Promise<void> {
  const q = H.queries[i]
  try {
    q.data.value = await q.run()
  } catch (err) {
    q.error.value = err
  } finally {
    q.isLoading.value = false
  }
  await nextTick()
}

async function mountCc() {
  const { default: View } = await import('./ApprovalCcView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: { to?: string }, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  await nextTick()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

function buttonByText(root: ParentNode, text: string): HTMLButtonElement | undefined {
  return [...root.querySelectorAll('button')].find((b) => (b.textContent ?? '').includes(text)) as HTMLButtonElement | undefined
}

describe('R29 行为：三分区 role/aria-label/顺序', () => {
  beforeEach(() => {
    H.reads = []
    H.readsError = null
    H.queries = []
    H.invalidations = 0
  })

  it('it1 三个 section 都有 role=region 与正确的 aria-label，且顺序为 概览→列表→返回', async () => {
    H.reads = [{ id: 'cc-1', title: '标题', applicationName: '应用', processName: '流程' }]
    const { host, unmount } = await mountCc()
    await runQuery()
    expect(host.querySelector('[data-testid="approval-cc-view"]')).not.toBeNull()
    const regions = [...host.querySelectorAll('section[role="region"]')]
    const labels = regions.map((r) => r.getAttribute('aria-label'))
    expect(labels.slice(0, 3)).toEqual(['待阅概览', '待阅列表', '返回审批'])
    unmount()
  })
})

describe('R29 行为：字段渲染与破折号兜底（it4）', () => {
  beforeEach(() => {
    H.reads = []
    H.readsError = null
    H.queries = []
    H.invalidations = 0
  })

  it('真实 fixture 行按名渲染，缺字段以破折号占位', async () => {
    H.reads = [
      { id: 'cc-1', title: '报销单标题', applicationName: '费用报销应用', processName: '报销审批流程', createTime: '2026-12-03 09:00' },
      { id: 'cc-2' },
    ]
    const { host, unmount } = await mountCc()
    await runQuery()
    const rows = [...host.querySelectorAll('[data-testid="approval-cc-row"]')]
    expect(rows).toHaveLength(2)
    expect(rows[0].textContent).toContain('标题：报销单标题')
    expect(rows[0].textContent).toContain('应用：费用报销应用')
    expect(rows[0].textContent).toContain('流程：报销审批流程')
    expect(rows[0].textContent).toContain('记录号：cc-1')
    expect(rows[0].textContent).toContain('记录时间：2026-12-03 09:00')
    expect(rows[1].textContent).toContain('标题：—')
    expect(rows[1].textContent).toContain('应用：—')
    expect(rows[1].textContent).toContain('流程：—')
    expect(rows[1].textContent).toContain('记录时间：—')
    expect(host.textContent).toContain('缺失时以破折号占位')
    unmount()
  })
})

describe('R29 行为：四态（it5）', () => {
  beforeEach(() => {
    H.reads = []
    H.readsError = null
    H.queries = []
    H.invalidations = 0
  })

  it('loading：查询未返回时显示共享加载态', async () => {
    const { host, unmount } = await mountCc()
    const status = host.querySelector('[role="status"]')
    expect(status?.textContent ?? '').toContain('加载中')
    unmount()
  })

  it('error：显示服务端原文与重试按钮，点重试触发刷新', async () => {
    H.readsError = new Error('500 服务暂不可用')
    const { host, unmount } = await mountCc()
    await runQuery()
    const alert = host.querySelector('[role="alert"]')
    expect(alert?.textContent ?? '').toContain('待阅记录加载失败：500 服务暂不可用')
    const retry = buttonByText(host, '重试')
    expect(retry).toBeTruthy()
    retry!.click()
    expect(H.invalidations).toBe(1)
    unmount()
  })

  it('empty：无记录显示空态', async () => {
    const { host, unmount } = await mountCc()
    await runQuery()
    expect(host.textContent).toContain('暂无待阅记录')
    unmount()
  })

  it('normal：有记录时渲染列表而不是空态', async () => {
    H.reads = [{ id: 'cc-9', title: '正常标题' }]
    const { host, unmount } = await mountCc()
    await runQuery()
    expect(host.querySelector('[data-testid="approval-cc-row"]')).not.toBeNull()
    expect(host.textContent).not.toContain('暂无待阅记录')
    unmount()
  })
})

describe('R29 行为：返回审批链接（it6）', () => {
  beforeEach(() => {
    H.reads = []
    H.readsError = null
    H.queries = []
    H.invalidations = 0
  })

  it('返回审批指向 /approval/todo，行内详情链接带记录 id', async () => {
    H.reads = [{ id: 'cc-1' }]
    const { host, unmount } = await mountCc()
    await runQuery()
    const back = host.querySelector('section[aria-label="返回审批"] a')
    expect(back?.getAttribute('href')).toBe('/approval/todo')
    const detail = host.querySelector('[data-testid="approval-cc-row"] a')
    expect(detail?.getAttribute('href')).toBe('/approval/detail/cc-1')
    unmount()
  })
})
