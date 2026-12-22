// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R508（t75）日志页「应用 / IP」空列诚实标注契约。
 *
 * 断链：x_cms_log 的 app_id / ip_address 是否出现由写端决定。row_to_json 对 NULL
 * 列不输出键，空串则输出 ""；旧模板 `item.app_id||'—'` 把两者都压成「—」，分不清
 * 「写端未采集」与「已采集但文档未关联应用」。
 * 本测试用真实 LogViewerApp 渲染四种行（有值 / 空串 / 字段缺失 / 时间缺失），断言：
 *   有值 → 原值；空串 → 未关联应用 / IP 为空；缺失 → 未采集应用 / 未采集客户端 IP；
 *   时间字段缺失 → '—'。
 * 反证：模板若退回 `item.app_id||'—'`，或 columnLabel 把三态压成一个「—」，DOM 断言必红；
 * 时间兜底若从 '—' 改成别值，时间断言必红。断言全部咬住渲染行为，不依赖源码文本。
 */
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const VIEW = resolve(import.meta.dirname, 'LogViewerApp.vue')

const ROWS = [
  { id: 'r508-full', app_id: 'app-oa', category_id: 'cat-oa', person_id: 'p1', operation_type: 'create', operation_level: 'info', operation_detail: 'd1', ip_address: '192.0.2.9', create_time: '2026-12-03 09:00:00' },
  { id: 'r508-empty', app_id: '', category_id: '', person_id: 'p2', operation_type: 'publish', operation_level: 'info', operation_detail: 'd2', ip_address: '', create_time: '2026-12-03 09:01:00' },
  { id: 'r508-absent', person_id: 'p3', operation_type: 'delete', operation_level: 'warn', operation_detail: 'd3', create_time: '2026-12-03 09:02:00' },
  { id: 'r508-notime', app_id: 'app-x', category_id: 'cat-x', person_id: 'p4', operation_type: 'view', operation_level: 'info', operation_detail: 'd4', ip_address: '192.0.2.10' },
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
    get: () =>
      Promise.resolve({
        success: true,
        data: { data: listRows, count: listRows.length, size: listRows.length, type: 'success', message: '', date: '', spent: 0, position: 0 },
      }),
    post: () => Promise.resolve({ success: true, data: {} }),
    put: () => Promise.resolve({ success: true, data: {} }),
    delete: () => Promise.resolve({ success: true, data: {} }),
  },
  ApiError: class ApiError extends Error { status = 0 },
}))
import { ref } from 'vue'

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
  return Array.from(host.querySelectorAll('tbody tr')).map((tr) =>
    Array.from(tr.querySelectorAll('td')).map((td) => (td.textContent ?? '').trim()),
  )
}

describe('R508 日志页应用/IP 空列如实标注', () => {
  // ①真挂载 DOM 行为：三态可区分。原静态反证 it 的 4 条源码断言
  //   （not `||'—'`、columnLabel 两处调用）原意全部由本用例的 DOM 结果覆盖：
  //   若退回 `item.app_id||'—'` 或 columnLabel 把三态压成「—」，
  //   rows[1][1]/rows[2][1]/rows[1][5]/rows[2][5] 必红。
  it('①三态在 DOM 中可区分：有值 / 空串 / 字段缺失', async () => {
    const { host, app } = await mountViewer()
    try {
      const rows = cellTexts(host)
      expect(rows.length).toBe(4)
      // 时间列插到第一列后，其余列索引整体后移一位。
      expect(rows[0][0]).toBe('2026-12-03 09:00')
      expect(rows[0][1]).toBe('app-oa')
      expect(rows[0][5]).toBe('192.0.2.9')
      expect(rows[1][1]).toBe('未关联应用')
      expect(rows[1][5]).toBe('IP 为空')
      expect(rows[2][1]).toBe('未采集应用')
      expect(rows[2][5]).toBe('未采集客户端 IP')
      expect(rows[2][0]).toBe('2026-12-03 09:02')
    } finally {
      app.unmount()
    }
  })

  // ②时间字段缺失兜底：原第 90 行是源码断言（item.create_time ? ... : '—'）。
  //   改为构造无 create_time 的 r508-notime 行，用真实渲染结果断言 '—'。
  it('②时间字段缺失时显示「—」（DOM 兜底，非源码断言）', async () => {
    const { host, app } = await mountViewer()
    try {
      const rows = cellTexts(host)
      expect(rows.length).toBe(4)
      expect(rows[3][0]).toBe('—')
    } finally {
      app.unmount()
    }
  })
})
