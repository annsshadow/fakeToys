// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R521（t127）日志操作详情中文化契约：
 *   x_cms_log.operation_detail 存英文短句，只在展示层映射；未收录保留原文（灰字）；
 *   CSV 导出仍用原始字段值。应用/IP 列由 R508 锁定，本测试不触碰。
 * 正向 5 条 + 反证 3 条（含删映射项的变异证明）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'
import { LOG_OPERATION_LABELS, isLogOperationMapped, logOperationText } from '../utils/logOperation'

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isError = ref(false)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err; isError.value = true }
    })
    return { data, error, isLoading: ref(true), isError, isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))
const ROWS = [
  { id: 'r521-known', operation_type: 'create', operation_level: 'info', person_id: 'p1', operation_detail: 'document created', create_time: '2026-12-03 09:00:00' },
  { id: 'r521-unknown', operation_type: 'custom', operation_level: 'info', person_id: 'p2', operation_detail: 'custom op', create_time: '2026-12-03 09:01:00' },
  { id: 'r521-empty', operation_type: 'noop', operation_level: 'info', person_id: 'p3', create_time: '2026-12-03 09:02:00' },
]
let listRows = ROWS
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ success: true, data: { data: listRows, count: listRows.length, size: listRows.length, type: 'success', message: '', date: '', spent: 0, position: 0 } }),
    post: () => Promise.resolve({ success: true, data: {} }),
    put: () => Promise.resolve({ success: true, data: {} }),
    delete: () => Promise.resolve({ success: true, data: {} }),
  },
  ApiError: class ApiError extends Error { status = 0 },
}))

const VIEW = resolve(import.meta.dirname, 'LogViewerApp.vue')
const src = (): string => readFileSync(VIEW, 'utf8')
const csvBlock = (): string => { const s = src(); const a = s.indexOf('function exportCsv'); const b = s.indexOf('</script>', a); return a < 0 || b < 0 ? '' : s.slice(a, b) }

beforeEach(() => { listRows = ROWS })

async function mountViewer() {
  const { default: View } = await import('./LogViewerApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
function detailCells(host: HTMLElement): HTMLElement[] {
  // 时间列插到第一列后，详情列索引从 5 后移到 6。
  return Array.from(host.querySelectorAll('tbody tr')).map((tr) => tr.querySelectorAll('td')[6] as HTMLElement)
}

describe('R521 日志操作详情中文化：正向', () => {
  it('①映射表覆盖 ≥6 种常见值且逐条中文', () => {
    expect(Object.keys(LOG_OPERATION_LABELS).length).toBeGreaterThanOrEqual(6)
    const expected: Array<[string, string]> = [
      ['document created', '创建文档'],
      ['document updated', '更新文档'],
      ['document deleted', '删除文档'],
      ['document published', '发布文档'],
      ['document canceled', '撤回文档'],
      ['document revoked', '撤回文档'],
      ['document reviewed', '审核文档'],
    ]
    for (const [raw, zh] of expected) expect(logOperationText(raw), raw).toBe(zh)
  })

  it('②映射函数被模板消费，且表头说明未收录按原样展示', () => {
    const s = src()
    expect(s, '模板未消费映射函数').toContain('logOperationText(item.operation_detail)')
    expect(s, '未从 utils/logOperation 引入').toContain("from '../utils/logOperation'")
    expect(s, '表头未说明未收录原文').toContain('详情（未收录原文按原样展示）')
  })

  it('③未命中回落原文，空值给「—」，不臆造中文', () => {
    expect(logOperationText('custom op')).toBe('custom op')
    expect(logOperationText('')).toBe('—')
    expect(logOperationText(undefined)).toBe('—')
    expect(isLogOperationMapped('custom op')).toBe(false)
    expect(isLogOperationMapped('document created')).toBe(true)
  })

  it('④CSV 导出保留原始 operation_detail 值（不经过映射函数）', () => {
    const s = src()
    expect(s, 'CSV 八列真字段被改').toContain("['operation_detail', 'operation_detail']")
    expect(csvBlock(), 'CSV 导出块缺失').not.toBe('')
    expect(csvBlock(), 'CSV 不应消费映射函数').not.toContain('logOperationText')
    expect(csvBlock(), 'CSV 应读原始字段').toContain('row[key]')
  })

  it('⑤运行时 DOM：已知值中文、未知值原文+灰字、缺省「—」', async () => {
    const { host, app } = await mountViewer()
    const cells = detailCells(host)
    expect(cells.length).toBe(3)
    expect(cells[0].textContent?.trim()).toBe('创建文档')
    expect(cells[1].textContent?.trim()).toBe('custom op')
    expect(cells[1].className, '未收录原文应加灰字样式').toContain('val-unmapped')
    expect(cells[2].textContent?.trim()).toBe('—')
    expect(cells[0].className, '已映射值不应标灰').not.toContain('val-unmapped')
    app.unmount(); host.remove()
  })
})

describe('R521 日志操作详情中文化：反证', () => {
  it('⑥去掉映射项后已知值退回英文（变异证明①的断言不是空转）', () => {
    const table = LOG_OPERATION_LABELS as Record<string, string>
    const saved = table['document created']
    try {
      delete table['document created']
      expect(logOperationText('document created')).toBe('document created')
    } finally {
      table['document created'] = saved
    }
    expect(logOperationText('document created')).toBe('创建文档')
  })

  it('⑦详情列不再裸出 item.operation_detail||\'—\'', () => {
    expect(src()).not.toContain("item.operation_detail||'—'")
    expect(src()).not.toMatch(/\{\{\s*item\.operation_detail\s*\}\}/)
  })

  it('⑧若 CSV 改走映射函数，导出值会变中文（反证④有约束力）', () => {
    expect(csvBlock()).not.toContain('logOperationText')
    // 同一原始值经映射后确实与原文不同：说明「CSV 走映射」这条路可被观测，不是空条件。
    expect(logOperationText('document created')).not.toBe('document created')
  })
})
