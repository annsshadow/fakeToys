// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R29 行为断言（t682）：三分区的 role/aria-label/顺序改为挂载后的 DOM 断言。
 *
 * 覆盖 R29 it1（:76-91）里可行为化的部分；MAIN_TS / FACADE_SRC 的文本断言仍保留在 R29
 * （理由：main.ts 有副作用不可 import；门面源码不是可运行组件）。
 *
 * t686：it4/it5/it6 的转换未完成（四态需要 reactive ref 的 query mock，改造中把已有用例
 * 弄红，已回退到本文件的最小绿态）。详见 docs/work/oa4rust/notes 的 t686 记录。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  reads: [] as unknown[],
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
    listMyReads: vi.fn(async () => ({ type: 'success', data: H.reads, count: H.reads.length })),
    listMyReadCompleted: vi.fn(async () => ({ type: 'success', data: [], count: 0 })),
    countMyReadCompleted: vi.fn(async () => ({ type: 'success', count: 0 })),
    markCcRead: vi.fn(async () => ({ type: 'success', data: { value: true } })),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = { value: null as unknown }
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((v) => {
        data.value = v
      })
      .catch(() => {})
    return {
      data,
      error: { value: null },
      isLoading: { value: false },
      isError: { value: false },
      refetch: () => {},
    }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

async function mountCc() {
  const { default: View } = await import('./ApprovalCcView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { template: '<a><slot /></a>' })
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
})
