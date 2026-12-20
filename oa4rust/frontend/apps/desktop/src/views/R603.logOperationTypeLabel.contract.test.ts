// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R603：日志查看器「操作」列中文化契约（x_cms_log.operation_type 机器值）。
 *
 * t754：模板/脚本接线与 CSV 列定义的源码断言改为**真挂载 LogViewerApp** 的行为断言：
 * 「操作」列渲染中文、未登记原样、空值「—」、详情列仍走自己的映射、CSV 仍导出原始
 * operation_type（截获 Blob 文本验证）。
 * 纯函数用例（映射表、大小写、裁空格、未登记不误伤）本来就是行为，原样保留。
 * 不可行为化：无（不再保留源码判据）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'
import { LOG_OPERATION_TYPE_LABELS, logOperationTypeText } from '../utils/logOperation'

const ROWS = [
  {
    id: 'r603-known',
    operation_type: 'create',
    operation_level: 'info',
    person_id: 'p1',
    operation_detail: 'document created',
    create_time: '2026-12-03 09:00:00',
  },
  {
    id: 'r603-unknown',
    operation_type: 'archive',
    operation_level: 'info',
    person_id: 'p2',
    operation_detail: 'custom op',
    create_time: '2026-12-03 09:01:00',
  },
  {
    id: 'r603-empty',
    operation_type: '',
    operation_level: 'info',
    person_id: 'p3',
    create_time: '2026-12-03 09:02:00',
  },
]
let listRows = ROWS
let exportedBlob: Blob | null = null

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () =>
      Promise.resolve({
        success: true,
        data: {
          data: listRows,
          count: listRows.length,
          size: listRows.length,
          type: 'success',
          message: '',
          date: '',
          spent: 0,
          position: 0,
        },
      }),
    post: () => Promise.resolve({ success: true, data: {} }),
    put: () => Promise.resolve({ success: true, data: {} }),
    delete: () => Promise.resolve({ success: true, data: {} }),
  },
  ApiError: class ApiError extends Error {
    status = 0
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isError = ref(false)
    Promise.resolve().then(async () => {
      try {
        data.value = await opts.queryFn()
      } catch (err) {
        error.value = err
        isError.value = true
      }
    })
    return { data, error, isLoading: ref(true), isError, isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

beforeEach(() => {
  listRows = ROWS
  exportedBlob = null
  ;(URL as any).createObjectURL = vi.fn((blob: Blob) => {
    exportedBlob = blob
    return 'blob:test'
  })
  ;(URL as any).revokeObjectURL = vi.fn()
  document.body.innerHTML = ''
})

async function mountViewer(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: View } = await import('./LogViewerApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

/** 按表头文字取列下标（列顺序变了也不会错位）。 */
function columnIndex(host: HTMLElement, title: string): number {
  const heads = Array.from(host.querySelectorAll('thead th'))
  const index = heads.findIndex((th) => (th.textContent ?? '').trim().includes(title))
  if (index < 0) throw new Error('缺少表头 ' + title)
  return index
}

function cells(host: HTMLElement, column: number): string[] {
  return Array.from(host.querySelectorAll('tbody tr')).map(
    (tr) => (tr.querySelectorAll('td')[column]?.textContent ?? '').trim(),
  )
}

describe('R603 日志「操作」列中文化（纯函数）', () => {
  it('正向：六个真实机器值都映射成中文，映射表恰好六个取值', () => {
    const expected: Array<[string, string]> = [
      ['create', '创建'],
      ['update', '更新'],
      ['delete', '删除'],
      ['publish', '发布'],
      ['publish_cancel', '撤回'],
      ['review', '审核'],
    ]
    for (const [raw, want] of expected) {
      expect(logOperationTypeText(raw), '操作类型 ' + raw + ' 必须中文化').toBe(want)
      expect(LOG_OPERATION_TYPE_LABELS[raw], '映射表缺 ' + raw).toBe(want)
    }
    expect(Object.keys(LOG_OPERATION_TYPE_LABELS).sort(), '映射表只登记这六个真实取值').toEqual([
      'create',
      'delete',
      'publish',
      'publish_cancel',
      'review',
      'update',
    ])
  })

  it('正向：未登记取值原样返回，不吞成「其他」或空串', () => {
    expect(logOperationTypeText('archive')).toBe('archive')
    expect(logOperationTypeText('LOGIN')).toBe('LOGIN')
    expect(logOperationTypeText('archive')).not.toBe('其他')
    expect(logOperationTypeText('archive').length).toBeGreaterThan(0)
  })

  it('边界：空值与纯空白给「—」，不吞成「其他」也不是空串', () => {
    for (const blank of [undefined, null, '', '   ', '\t\n']) {
      const text = logOperationTypeText(blank)
      expect(text, '空值须展示占位符').toBe('—')
      expect(text, '空值不得吞成「其他」').not.toBe('其他')
      expect(text.length, '空值不得返回空串').toBeGreaterThan(0)
    }
  })

  it('边界：大小写不敏感，已登记取值的任意大小写都映射成中文', () => {
    expect(logOperationTypeText('CREATE')).toBe('创建')
    expect(logOperationTypeText('Publish_Cancel')).toBe('撤回')
    expect(logOperationTypeText('ReViEw')).toBe('审核')
  })

  it('边界：前后空格被裁掉后仍按登记值映射', () => {
    expect(logOperationTypeText('  create  ')).toBe('创建')
    expect(logOperationTypeText('\tdelete\n')).toBe('删除')
  })

  it('边界：未登记的取值不被误伤', () => {
    expect(logOperationTypeText('publish-cancel')).toBe('publish-cancel')
    expect(logOperationTypeText('publish_cancel_extra')).toBe('publish_cancel_extra')
    expect(logOperationTypeText('Create')).toBe('创建')
  })
})

describe('R603 日志「操作」列中文化（挂载行为）', () => {
  it('「操作」列渲染中文映射：已登记中文、未登记原样、空值「—」，且不直出原始值', async () => {
    const { host, unmount } = await mountViewer()
    try {
      const opColumn = columnIndex(host, '操作')
      expect(cells(host, opColumn)).toEqual(['创建', 'archive', '—'])
    } finally {
      unmount()
    }
  })

  it('「详情」列口径零改动：仍走自己的映射（未收录原文原样）', async () => {
    const { host, unmount } = await mountViewer()
    try {
      const detailColumn = columnIndex(host, '详情')
      expect(cells(host, detailColumn)).toEqual(['创建文档', 'custom op', '—'])
    } finally {
      unmount()
    }
  })

  it('CSV 导出仍是原始 operation_type（截获 Blob 文本，不走中文映射）', async () => {
    const { host, unmount } = await mountViewer()
    try {
      ;(host.querySelector('[data-testid="log-export-csv"]') as HTMLButtonElement).click()
      await nextTick()
      expect(exportedBlob, '导出没有生成 Blob').not.toBeNull()
      const text = await exportedBlob!.text()
      expect(text, 'CSV 表头缺原始字段名').toContain('operation_type')
      expect(text, 'CSV 丢了原始机器值').toContain('create')
      expect(text, 'CSV 不应改成中文映射').not.toContain('创建')
    } finally {
      unmount()
    }
  })

  it('筛选仍按原始 operation_type 匹配', async () => {
    const { host, unmount } = await mountViewer()
    try {
      const search = host.querySelector('#log-search') as HTMLInputElement
      search.value = 'archive'
      search.dispatchEvent(new Event('input'))
      await nextTick()
      expect(host.querySelectorAll('tbody tr')).toHaveLength(1)

      search.value = 'create'
      search.dispatchEvent(new Event('input'))
      await nextTick()
      expect(host.querySelectorAll('tbody tr')).toHaveLength(1)

      search.value = 'zzz-no-match'
      search.dispatchEvent(new Event('input'))
      await nextTick()
      expect(host.querySelectorAll('tbody tr')).toHaveLength(0)
    } finally {
      unmount()
    }
  })
})
