// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t988：desktop 列表分页边界——服务端分页结果集缩小后页码不得停在越界空页。
 *
 * 真挂载 ContentDocumentsView：
 *  - 翻到第 2 页后把 total 从 21 降到 20（删末条后服务端新 count），
 *    页码必须回退到第 1 页，不得停在「第 2 / 1 页」的空页；
 *  - total 未越界（21→25）时页码保持在合法页，不误回退。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({ listData: null as any }))
H.listData = ref<any>(null)

vi.mock('@tanstack/vue-query', () => ({
  useQuery: () => ({
    data: H.listData,
    error: ref(null),
    isLoading: ref(false),
    isError: ref(false),
    refetch: () => Promise.resolve(),
  }),
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  contentCenterService: {
    listMyDocuments: () => Promise.resolve({ type: 'success', data: {} }),
    listColumnOptions: () => Promise.resolve({ type: 'success', data: [] }),
    getDocumentDetail: () => Promise.resolve({ type: 'success', data: {} }),
    deleteDocument: () => Promise.resolve({ type: 'success', data: {} }),
  },
}))

vi.mock('@oa4rust/ui', () => ({
  PageHeader: { template: '<div />' },
  NoticeBar: { template: '<div />' },
  EmptyState: { props: ['title'], template: '<div data-testid="empty">{{ title }}</div>' },
  AsyncState: { template: '<div><slot /></div>' },
  StatusTag: { props: ['status'], template: '<span>{{ status }}</span>' },
  Pagination: {
    props: ['page', 'pageSize', 'total'],
    emits: ['update:page', 'update:pageSize'],
    template:
      '<span data-testid="page">{{ page }}</span>' +
      '<button data-testid="page-next" @click="$emit(\'update:page\', page + 1)">next</button>',
  },
  ConfirmDialog: {
    props: ['open'],
    emits: ['confirm', 'cancel'],
    template: '<button v-if="open" data-testid="confirm" @click="$emit(\'confirm\')">确认</button>',
  },
  DataTable: {
    props: ['columns', 'rows', 'rowKey'],
    template:
      '<table><tbody><tr v-for="(row, i) in rows" :key="rowKey(row, i)" data-testid="content-document-row"><td>{{ row.title }}</td></tr></tbody></table>',
  },
}))

async function settle(rounds = 60): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mount(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const mod = await import('./ContentDocumentsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(mod.default)
  app.mount(host)
  await settle()
  return { host, app }
}

function pageNo(host: HTMLElement): string {
  return (host.querySelector('[data-testid="page"]')?.textContent ?? '').trim()
}

function goNext(host: HTMLElement): void {
  ;(host.querySelector('[data-testid="page-next"]') as HTMLElement).click()
}

afterEach(() => {
  document.body.innerHTML = ''
  H.listData.value = null
})

describe('t988 服务端分页结果集缩小后的页码回退', () => {
  it('删末条使 total 21→20：第 2 页回退到第 1 页，不停在越界空页', async () => {
    H.listData.value = { data: [{ id: 'd1', title: '文档1', status: 'draft' }], count: 21 }
    const { host, app } = await mount()
    goNext(host)
    await settle()
    expect(pageNo(host)).toBe('2')
    // 删除当前页唯一一条后，服务端返回的新 count 只剩一页。
    H.listData.value = { data: [{ id: 'd1', title: '文档1', status: 'draft' }], count: 20 }
    await settle()
    expect(pageNo(host), '结果集缩小到只剩 1 页时页码应回退，不得停在越界空页').toBe('1')
    app.unmount()
  })

  it('total 未越界（21→25）时页码保持合法页，不误回退', async () => {
    H.listData.value = { data: [{ id: 'd1', title: '文档1', status: 'draft' }], count: 21 }
    const { host, app } = await mount()
    goNext(host)
    await settle()
    H.listData.value = { data: [{ id: 'd1', title: '文档1', status: 'draft' }], count: 25 }
    await settle()
    expect(pageNo(host)).toBe('2')
    app.unmount()
  })
})
