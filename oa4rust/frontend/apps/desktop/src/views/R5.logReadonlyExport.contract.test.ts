// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R5（t21）日志只读导出契约：筛选/分页/CSV 在 R23 三段结构内新增，零写端点，CSV 真字段真名。
 *
 * t781：原来整份测试读 LogViewerApp.vue 源码字符串（tpl/between + toContain）。现在真挂载视图，
 * 只断言用户可见结果与真实调用：
 *   - 筛选控件确实在「日志筛选」分区内，且级别/日期筛选真的改变表格行；
 *   - 导出按钮在同一分区内，点击后用 Blob + createObjectURL 生成 CSV，内容是当前筛选结果；
 *   - 全程只有 api.get，没有 post/put/delete；
 *   - CSV 表头是 x_cms_log 真字段，不塞端点外字段；
 *   - 分页控件在「日志结果」分区内，翻页与每页大小真的生效。
 * 原「源码里必须出现 new Blob / URL.createObjectURL / filtered.value.map」等接线断言由上述运行时断言覆盖。
 */
import { createApp, nextTick } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  rows: [] as Array<Record<string, unknown>>,
  get: vi.fn(),
  post: vi.fn(),
  put: vi.fn(),
  remove: vi.fn(),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: { get: H.get, post: H.post, put: H.put, delete: H.remove },
  ApiError: class ApiError extends Error { status = 0 },
}))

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
import { ref } from 'vue'

function makeRows(n = 25): Array<Record<string, unknown>> {
  return Array.from({ length: n }, (_, i) => ({
    id: `r${i + 1}`,
    app_id: `app-${i + 1}`,
    operation_type: i % 2 ? 'publish' : 'create',
    operation_level: ['info', 'warn', 'error'][i % 3],
    operation_detail: `detail-${i + 1}`,
    person_id: `p${i + 1}`,
    ip_address: `192.0.2.${i + 1}`,
    create_time: `2026-12-${String(i + 1).padStart(2, '0')} 09:00:00`,
  }))
}

let capturedBlob: { text: string } | null = null
const createObjectURL = vi.fn((b: { text: string }) => { capturedBlob = b; return 'blob:t781' })
const revokeObjectURL = vi.fn()

class CapturingBlob {
  text: string
  constructor(parts: unknown[]) { this.text = parts.map(String).join('') }
}

beforeEach(() => {
  H.rows = makeRows()
  H.get.mockReset().mockImplementation(() =>
    Promise.resolve({ success: true, data: { data: H.rows, count: H.rows.length, size: H.rows.length, type: 'success', message: '', date: '', spent: 0, position: 0 } }),
  )
  H.post.mockReset().mockResolvedValue({ success: true, data: {} })
  H.put.mockReset().mockResolvedValue({ success: true, data: {} })
  H.remove.mockReset().mockResolvedValue({ success: true, data: {} })
  capturedBlob = null
  createObjectURL.mockClear()
  revokeObjectURL.mockClear()
  document.body.innerHTML = ''
  Object.defineProperty(URL, 'createObjectURL', { value: createObjectURL, configurable: true })
  Object.defineProperty(URL, 'revokeObjectURL', { value: revokeObjectURL, configurable: true })
  vi.stubGlobal('Blob', CapturingBlob)
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

async function mountViewer() {
  const { default: View } = await import('./LogViewerApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function region(host: HTMLElement, name: string): HTMLElement {
  const el = host.querySelector(`[role="region"][aria-label="${name}"]`)
  expect(el, `缺少分区 ${name}`).not.toBeNull()
  return el as HTMLElement
}
function tableRows(host: HTMLElement): HTMLElement[] {
  return Array.from(host.querySelectorAll('tbody tr')) as HTMLElement[]
}
function csvLines(): string[] {
  expect(capturedBlob, '导出未生成 Blob').not.toBeNull()
  return (capturedBlob as { text: string }).text.replace(/^\uFEFF/, '').split('\n')
}

describe('R5 日志只读导出：筛选/分页/CSV 三段内增强 + 零写端点', () => {
  it('时间范围与级别筛选控件都在「日志筛选」分区内，且筛选真的生效', async () => {
    const { host, app } = await mountViewer()
    try {
      const filter = region(host, '日志筛选')
      expect(filter.querySelector('#log-date-from'), '起始日期').not.toBeNull()
      expect(filter.querySelector('#log-date-to'), '截止日期').not.toBeNull()
      expect(filter.querySelector('#log-level'), '级别').not.toBeNull()

      const level = filter.querySelector('#log-level') as HTMLSelectElement
      level.value = 'warn'
      level.dispatchEvent(new Event('change'))
      await nextTick()
      let rows = tableRows(host)
      expect(rows.length).toBe(8)
      expect(rows.every((r) => r.textContent?.includes('warn'))).toBe(true)

      level.value = ''
      level.dispatchEvent(new Event('change'))
      const from = filter.querySelector('#log-date-from') as HTMLInputElement
      from.value = '2026-12-20'
      from.dispatchEvent(new Event('input'))
      await nextTick()
      rows = tableRows(host)
      expect(rows.length, '日期筛选后只剩 12-20 起的 6 条').toBe(6)
      expect(rows.every((r) => /2026-12-(2\d|3\d)/.test(r.textContent ?? ''))).toBe(true)
    } finally {
      app.unmount()
    }
  })

  it('导出 CSV 按钮在日志筛选分区内，且导出的是当前筛选结果（纯前端）', async () => {
    const { host, app } = await mountViewer()
    try {
      const filter = region(host, '日志筛选')
      const level = filter.querySelector('#log-level') as HTMLSelectElement
      level.value = 'warn'
      level.dispatchEvent(new Event('change'))
      await nextTick()

      const btn = filter.querySelector('[data-testid="log-export-csv"]') as HTMLButtonElement
      expect(btn, '导出按钮须在日志筛选分区内').not.toBeNull()
      btn.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await nextTick()

      expect(createObjectURL, '须用 createObjectURL 生成下载地址').toHaveBeenCalledTimes(1)
      expect(revokeObjectURL, '下载后须回收 URL').toHaveBeenCalledTimes(1)
      const lines = csvLines()
      expect(lines.length, '表头 + 8 条 warn').toBe(9)
      expect(lines.slice(1).every((l) => l.includes('warn'))).toBe(true)
      expect(lines.slice(1).some((l) => l.includes('info'))).toBe(false)
    } finally {
      app.unmount()
    }
  })

  it('零写端点：日志页只用 api.get，不调用 post/put/delete', async () => {
    const { host, app } = await mountViewer()
    try {
      expect(H.get).toHaveBeenCalledTimes(1)
      expect(H.get).toHaveBeenCalledWith('/log/list')
      const btn = host.querySelector('[data-testid="log-export-csv"]') as HTMLButtonElement
      btn.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await nextTick()
      expect(H.post).not.toHaveBeenCalled()
      expect(H.put).not.toHaveBeenCalled()
      expect(H.remove).not.toHaveBeenCalled()
    } finally {
      app.unmount()
    }
  })

  it('CSV 表头用 x_cms_log 真字段真名，不塞端点外字段', async () => {
    const { host, app } = await mountViewer()
    try {
      const btn = host.querySelector('[data-testid="log-export-csv"]') as HTMLButtonElement
      btn.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await nextTick()
      const [header, first] = csvLines()
      expect(header).toBe('id,app_id,operation_type,operation_level,operation_detail,person_id,ip_address,create_time')
      for (const fake of ['title', 'processName', 'applicationName', 'createTime']) {
        expect(header.split(','), '禁塞端点外字段 ' + fake).not.toContain(fake)
      }
      expect(first).toBe('r1,app-1,create,info,detail-1,p1,192.0.2.1,2026-12-01 09:00:00')
    } finally {
      app.unmount()
    }
  })

  it('前端分页控件在日志结果分区内，翻页与每页大小真的生效', async () => {
    const { host, app } = await mountViewer()
    try {
      const result = region(host, '日志结果')
      const pager = result.querySelector('nav[aria-label="日志分页"]')
      expect(pager, '分页控件须在日志结果分区内').not.toBeNull()
      expect(tableRows(host).length, '默认每页 20').toBe(20)

      const next = Array.from(pager!.querySelectorAll('button')).find((b) => b.textContent?.includes('下一页')) as HTMLButtonElement
      next.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await nextTick()
      expect(tableRows(host).length).toBe(5)
      expect(pager!.textContent).toContain('第 2 / 2 页')

      const size = pager!.querySelector('#log-page-size') as HTMLSelectElement
      size.value = '10'
      size.dispatchEvent(new Event('change'))
      await nextTick()
      expect(tableRows(host).length, '每页改 10 后回到第 1 页').toBe(10)
      expect(pager!.textContent).toContain('第 1 / 3 页')
    } finally {
      app.unmount()
    }
  })
})
