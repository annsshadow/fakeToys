// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R29 行为断言（t682）：三分区的 role/aria-label/顺序改为挂载后的 DOM 断言。
 *
 * 覆盖 R29 it1（:76-91）里可行为化的部分；MAIN_TS / FACADE_SRC 的文本断言仍保留在 R29
 * （理由：main.ts 有副作用不可 import；门面源码不是可运行组件）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  reads: [] as unknown[],
  mode: 'ok' as 'ok' | 'loading' | 'error',
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => ({ data: { data: H.reads } })),
    post: vi.fn(async () => ({ data: {} })),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  approvalTaskService: {
    listMyReads: vi.fn(async () => {
      if (H.mode === 'loading') return new Promise(() => {})
      if (H.mode === 'error') throw new Error('列表加载失败')
      return { type: 'success', data: H.reads, count: H.reads.length }
    }),
    listMyReadCompleted: vi.fn(async () => ({ type: 'success', data: [], count: 0 })),
    countMyReadCompleted: vi.fn(async () => ({ type: 'success', count: 0 })),
    markCcRead: vi.fn(async () => ({ type: 'success', data: { value: true } })),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = refLike<unknown>(null)
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((v) => {
        data.value = v
      })
      .catch(() => {})
    return { data, error: refLike<unknown>(null), isLoading: refLike(false), isError: refLike(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

function refLike<T>(initial: T) {
  return { value: initial } as { value: T }
}

async function mountCc() {
  const { default: View } = await import('./ApprovalCcView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  // 模板里用了 router-link：给一个最小替身，避免引入真 router。
  app.component('router-link', { props: ['to'], template: '<a :href="String(to)"><slot /></a>' })
  app.mount(host)
  await new Promise((r) => setTimeout(r, 0))
  await nextTick()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

describe('R29 行为：三区块 role/aria-label/顺序', () => {
  beforeEach(() => {
    H.reads = []
    H.mode = 'ok'
  })

  it('三个 section 都有 role=region 与正确的 aria-label，且顺序为 概览→列表→返回', async () => {
    H.reads = [{ id: 'cc-1', title: '标题', applicationName: '应用', processName: '流程' }]
    const { host, unmount } = await mountCc()
    expect(host.querySelector('[data-testid="approval-cc-view"]')).not.toBeNull()
    const regions = [...host.querySelectorAll('section[role="region"]')]
    const labels = regions.map((r) => r.getAttribute('aria-label'))
    expect(labels.slice(0, 3)).toEqual(['待阅概览', '待阅列表', '返回审批'])
    unmount()
  })

  it('四态：loading/error/empty/list', async () => {
    H.mode = 'loading'
    let m = await mountCc()
    expect(m.host.querySelector('[role="status"]')).not.toBeNull()
    m.unmount()

    H.mode = 'error'
    m = await mountCc()
    expect(m.host.querySelector('[role="alert"]')).not.toBeNull()
    m.unmount()

    H.mode = 'ok'
    H.reads = []
    m = await mountCc()
    expect(m.host.textContent).toContain('暂无待阅记录')
    m.unmount()

    H.reads = [{ id: 'cc-1', title: '标题', applicationName: '应用', processName: '流程' }]
    m = await mountCc()
    expect(m.host.querySelectorAll('[data-testid="approval-cc-row"]').length).toBe(1)
    m.unmount()
  })

  it('返回审批：渲染指向 /approval/todo 的真链接', async () => {
    const { host, unmount } = await mountCc()
    const back = host.querySelector('section[aria-label="返回审批"]')
    expect(back?.querySelector('a[href="/approval/todo"]')).not.toBeNull()
    unmount()
  })
})
