// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R565：日志查看器「时间」列、筛选零结果的真空态、关键字匹配详情列。
 * 反证：时间列挪到最后一列 / 删掉 filtered 空态 / 关键字匹配去掉 operation_detail，三条都必须判红。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const VIEW = resolve(import.meta.dirname, 'LogViewerApp.vue')
const SRC = readFileSync(VIEW, 'utf8')

const ROWS = [
  { id: 'v1', app_id: 'app-a', operation_type: 'create', operation_level: 'info', person_id: 'p1', operation_detail: 'document deleted', create_time: '2026-12-03 09:00:00' },
  { id: 'v2', app_id: 'app-b', operation_type: 'update', operation_level: 'warn', person_id: 'p2', operation_detail: 'custom op', create_time: '' },
  { id: 'v3', app_id: 'app-c', operation_type: 'delete', operation_level: 'error', person_id: 'p3', operation_detail: '' },
]
let listRows: any[] = ROWS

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
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ success: true, data: { data: listRows, count: listRows.length, size: listRows.length, type: 'success', message: '', date: '', spent: 0, position: 0 } }),
    post: () => Promise.resolve({ success: true, data: {} }),
    put: () => Promise.resolve({ success: true, data: {} }),
    delete: () => Promise.resolve({ success: true, data: {} }),
  },
  ApiError: class ApiError extends Error { status = 0 },
}))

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
function cellTexts(host: HTMLElement): string[][] {
  return Array.from(host.querySelectorAll('tbody tr')).map((tr) => Array.from(tr.querySelectorAll('td')).map((td) => (td.textContent ?? '').trim()))
}
function setInput(host: HTMLElement, selector: string, value: string): void {
  const el = host.querySelector(selector) as HTMLInputElement
  el.value = value
  el.dispatchEvent(new Event('input', { bubbles: true }))
}
function clickButton(host: HTMLElement, label: string): void {
  const btn = [...host.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === label)
  if (!btn) throw new Error('缺少按钮：' + label)
  btn.dispatchEvent(new MouseEvent('click', { bubbles: true }))
}
async function flush(): Promise<void> { for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() } }

interface Guard { id: string; run: (source: string) => string }
const GUARDS: Guard[] = [
  {
    id: '①时间列在第一列',
    run: (source) => {
      if (!source.includes('formatBusinessDateTime(')) return '时间列未复用既有格式化器'
      const th = source.indexOf("{ key: 'create_time', label: '时间' }")
      const app = source.indexOf("{ key: 'app_id', label: '应用' }")
      if (th < 0) return '缺时间列表头'
      if (app < 0 || th > app) return '时间列不在第一列'
      const tdTime = source.indexOf('formatBusinessDateTime(item.create_time)')
      const tdApp = source.indexOf("columnLabel(item.app_id, '未采集应用', '未关联应用')")
      if (tdTime < 0 || tdApp < 0 || tdTime > tdApp) return '时间单元格不在应用列之前'
      return ''
    },
  },
  {
    id: '②筛选后空态在数据源空态与表格之间',
    run: (source) => {
      const result = source.slice(source.indexOf('aria-label="日志结果"'))
      const lines = result.split('\n')
      const i = lines.findIndex((l) => l.includes('v-if="loading"'))
      if (i < 0) return '缺 loading 态'
      if (!lines[i + 2]?.includes('v-else-if="items.length === 0"')) return '数据源空态不在原位'
      if (!lines[i + 3]?.includes('v-else-if="filtered.length === 0"')) return '筛选后空态不在数据源空态与表格之间'
      // 筛选后空态块自身跨多行，不能按固定行号找表格：取它之后第一个 v-else 分支，必须是表格。
      const rest = lines.slice(i + 4)
      const nextBranch = rest.findIndex((l) => /v-(else-if|else)\b/.test(l))
      const branch = nextBranch >= 0 ? rest.slice(Math.max(0, nextBranch - 1), nextBranch + 4).join(' ') : ''
      if (nextBranch < 0 || !branch.includes('<DataTable') || !branch.includes('v-else')) return '表格未紧随筛选后空态'
      return ''
    },
  },
  {
    id: '③关键字匹配详情列',
    run: (source) => {
      if (!source.includes('detail.toLowerCase().includes(kw)')) return '关键字未匹配详情原文'
      if (!source.includes('detailZh.toLowerCase().includes(kw)')) return '关键字未匹配详情中文化文本'
      if (!source.includes('placeholder="搜索应用 / 操作 / 成员 / 详情…"')) return '占位符未提及详情'
      return ''
    },
  },
]
function failuresOf(source: string): string[] {
  return GUARDS.map((g) => ({ id: g.id, reason: g.run(source) })).filter((g) => g.reason).map((g) => g.id + '：' + g.reason)
}
function passedCount(source: string): number { return GUARDS.filter((g) => !g.run(source)).length }

describe('R565 日志查看器时间列 / 筛选空态 / 详情关键字', () => {
  it('①基线：三条源码守卫全部通过', () => {
    expect(failuresOf(SRC)).toEqual([])
    expect(passedCount(SRC)).toBe(GUARDS.length)
  })

  it('②运行时：时间列第一列，缺失与空串都为「—」', async () => {
    const { host, app } = await mountViewer()
    const rows = cellTexts(host)
    expect(rows.length).toBe(3)
    expect(rows[0][0]).toBe('2026-12-03 09:00')
    expect(rows[0][1]).toBe('app-a')
    expect(rows[1][0]).toBe('—')
    expect(rows[2][0]).toBe('—')
    app.unmount(); host.remove()
  })

  it('③运行时：筛选零结果显示真空态且不再渲染空表格', async () => {
    const { host, app } = await mountViewer()
    setInput(host, '#log-search', 'zzz-nothing')
    await flush()
    const empty = host.querySelector('[data-testid="log-empty-filtered"]')
    expect(empty, '缺筛选后空态').not.toBeNull()
    expect(host.querySelector('table.data-table'), '零结果仍渲染表格').toBeNull()
    const text = empty?.textContent ?? ''
    expect(text).toContain('当前筛选条件下没有日志')
    expect(text).toContain('已加载 3 条日志')
    app.unmount(); host.remove()
  })

  it('④运行时：清空筛选恢复全部结果并清空控件', async () => {
    const { host, app } = await mountViewer()
    setInput(host, '#log-search', 'zzz-nothing')
    await flush()
    clickButton(host, '清空筛选')
    await flush()
    expect(cellTexts(host).length).toBe(3)
    expect((host.querySelector('#log-search') as HTMLInputElement).value).toBe('')
    expect((host.querySelector('#log-level') as HTMLSelectElement).value).toBe('')
    expect(host.querySelector('[data-testid="log-empty-filtered"]')).toBeNull()
    app.unmount(); host.remove()
  })

  it('⑤运行时：关键字命中详情列中文化文本', async () => {
    const { host, app } = await mountViewer()
    setInput(host, '#log-search', '删除文档')
    await flush()
    const rows = cellTexts(host)
    expect(rows.length).toBe(1)
    expect(rows[0][6]).toBe('删除文档')
    app.unmount(); host.remove()
  })

  it('⑥反证：时间列挪到最后一列时守卫①必红', () => {
    const mutated = SRC.replace("  { key: 'create_time', label: '时间' },\n", '').replace(
      "  { key: 'operation_detail', label: '详情（未收录原文按原样展示）' },",
      "  { key: 'operation_detail', label: '详情（未收录原文按原样展示）' },\n  { key: 'create_time', label: '时间' },",
    )
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['①时间列在第一列：时间列不在第一列'])
    expect(passedCount(mutated)).toBe(GUARDS.length - 1)
  })

  it('⑦反证：删掉筛选后空态时守卫②必红', () => {
    const mutated = SRC.replace('v-else-if="filtered.length === 0"', 'v-else-if="items.length === 0"')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['②筛选后空态在数据源空态与表格之间：筛选后空态不在数据源空态与表格之间'])
    expect(passedCount(mutated)).toBe(GUARDS.length - 1)
  })

  it('⑧反证：关键字匹配去掉 operation_detail 时守卫③必红', () => {
    const mutated = SRC.replace('        detail.toLowerCase().includes(kw) ||\n        detailZh.toLowerCase().includes(kw)\n', '')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['③关键字匹配详情列：关键字未匹配详情原文'])
    expect(passedCount(mutated)).toBe(GUARDS.length - 1)
  })
})
