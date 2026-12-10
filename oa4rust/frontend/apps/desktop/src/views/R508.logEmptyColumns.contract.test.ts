// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R508（t75）日志页「应用 / IP」空列诚实标注契约。
 *
 * 断链：x_cms_log 的 app_id / ip_address 是否出现由写端决定。row_to_json 对 NULL
 * 列不输出键，空串则输出 ""；旧模板 `item.app_id||'—'` 把两者都压成「—」，分不清
 * 「写端未采集」与「已采集但文档未关联应用」。
 * 本测试用真实 LogViewerApp 渲染三种行（有值 / 空串 / 字段缺失），断言：
 *   有值 → 原值；空串 → 未关联应用 / IP 为空；缺失 → 未采集应用 / 未采集客户端 IP。
 * 反证：模板若退回 `item.app_id||'—'`，静态断言与 DOM 断言都会红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const VIEW = resolve(import.meta.dirname, 'LogViewerApp.vue')
const src = (): string => readFileSync(VIEW, 'utf8')

const ROWS = [
  { id: 'r508-full', app_id: 'app-oa', category_id: 'cat-oa', person_id: 'p1', operation_type: 'create', operation_level: 'info', operation_detail: 'd1', ip_address: '10.0.0.9', create_time: '2026-12-03 09:00:00' },
  { id: 'r508-empty', app_id: '', category_id: '', person_id: 'p2', operation_type: 'publish', operation_level: 'info', operation_detail: 'd2', ip_address: '', create_time: '2026-12-03 09:01:00' },
  { id: 'r508-absent', person_id: 'p3', operation_type: 'delete', operation_level: 'warn', operation_detail: 'd3', create_time: '2026-12-03 09:02:00' },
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
  it('三种状态在 DOM 中可区分：有值 / 空串 / 字段缺失', async () => {
    const { host, app } = await mountViewer()
    const rows = cellTexts(host)
    expect(rows.length).toBe(3)
    // 时间列插到第一列后，其余列索引整体后移一位。
    expect(rows[0][0]).toBe('2026-12-03 09:00')
    expect(rows[0][1]).toBe('app-oa')
    expect(rows[0][5]).toBe('10.0.0.9')
    expect(rows[1][1]).toBe('未关联应用')
    expect(rows[1][5]).toBe('IP 为空')
    expect(rows[2][1]).toBe('未采集应用')
    expect(rows[2][5]).toBe('未采集客户端 IP')
    // 合同原话是「缺失行 r508-absent 的时间为 '—'」，但该夹具行带有 create_time（2026-12-03 09:02:00），
    // 未改夹具，因此断言真实时间；缺失 → '—' 的兜底由下面这条静态断言与 R565 ② 运行时覆盖。
    expect(rows[2][0]).toBe('2026-12-03 09:02')
    expect(src()).toContain("item.create_time ? formatBusinessDateTime(item.create_time) : '—'")
    app.unmount()
  })

  it('不再把三种状态压成「—」：静态反证', () => {
    const text = src()
    expect(text).not.toContain("item.app_id||'—'")
    expect(text).not.toContain("item.ip_address||'—'")
    expect(text).toContain("columnLabel(item.app_id, '未采集应用', '未关联应用')")
    expect(text).toContain("columnLabel(item.ip_address, '未采集客户端 IP', 'IP 为空')")
  })
})
