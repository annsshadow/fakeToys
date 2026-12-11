// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R520 已办行文案可读性（t126）：应用空串回落「—」、UUID 形态流程名不进主文案、时间去微秒。
 * 运行期 jsdom 挂载真实视图；正向 4 条 + 反证 3 条。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'
import { formatBusinessDateTime } from '../utils/date'

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => { try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false } })
    return { data, error, isLoading, refetch: () => {} }
  },
}))

const V = resolve(import.meta.dirname, './ApprovalDoneView.vue')
const src = readFileSync(V, 'utf8')

const DONE_PATH = '/processplatform/assemble/surface/taskcompleted/list/my/paging/1/size/20'
const UUID = '6c79071d-56d1-4c4b-a1da-fa7584a5dce8'
const MICROS = '2026-12-10T05:23:15.827213'
const ROWS = [
  {
    id: 'row-empty-app',
    title: '空应用行',
    applicationName: '',
    processName: UUID,
    process: UUID,
    createTime: MICROS,
    completedTime: MICROS,
  },
  {
    id: 'row-readable',
    title: '可读行',
    applicationName: '费用报销应用',
    processName: '报销审批流程',
    createTime: '2026-11-30T09:00:00',
  },
]
let doneResponse: unknown[] = ROWS
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => (path === DONE_PATH ? { data: { data: doneResponse } } : { data: [] })),
    post: vi.fn(async () => ({ data: [] })),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

async function mountDone() {
  const { default: View } = await import('./ApprovalDoneView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }
function rowByTitle(host: HTMLElement, title: string): HTMLElement {
  const rows = [...host.querySelectorAll('[data-testid="approval-done-row"]')] as HTMLElement[]
  const row = rows.find((r) => (r.querySelector('.done-title')?.textContent ?? '').includes(title))
  if (!row) throw new Error('行未渲染：' + title)
  return row
}
function metaSpans(row: HTMLElement): string[] {
  return [...row.querySelectorAll('.done-meta > span')].map((s) => (s.textContent ?? '').trim())
}

describe('R520 已办行文案：正向（空应用、UUID 流程、时间去微秒、可读名照常）', () => {
  beforeEach(() => { doneResponse = ROWS })

  it('①空 applicationName 渲染「应用：—」，不留空白', async () => {
    const { host, app } = await mountDone(); await flush()
    const spans = metaSpans(rowByTitle(host, '空应用行'))
    const appSpan = spans.find((s) => s.startsWith('应用：'))
    expect(appSpan, '应用列缺失').toBe('应用：—')
    app.unmount(); host.remove()
  })

  it('②UUID 形态 processName 不进主文案：主span「流程：—」+ 灰字折叠副文本，完整 UUID 不出现', async () => {
    const { host, app } = await mountDone(); await flush()
    const row = rowByTitle(host, '空应用行')
    const spans = metaSpans(row)
    const main = spans.filter((s) => s.startsWith('流程：'))
    expect(main.length, '流程主span 唯一').toBe(1)
    expect(main[0], 'UUID 占据主文案').toBe('流程：—')
    const hint = row.querySelector('.done-key-hint')
    expect(hint, '灰字原始值缺失').not.toBeNull()
    expect(hint?.textContent ?? '', '灰字应走 processTitle 折叠').toContain('流程 · ')
    expect(row.textContent ?? '', '完整 UUID 不得出现在行内').not.toContain(UUID)
    app.unmount(); host.remove()
  })

  it('③时间经 formatBusinessDateTime 渲染：源码消费该工具，DOM 不含微秒与 +08', async () => {
    expect(src, '未从 utils/date 引入 formatBusinessDateTime').toContain("import { formatBusinessDateTime } from '../utils/date'")
    expect(src, '未调用 formatBusinessDateTime').toContain('formatBusinessDateTime(')
    expect(formatBusinessDateTime(MICROS), '工具本身应截到分钟').toBe('2026-12-10 05:23')
    const { host, app } = await mountDone(); await flush()
    const text = rowByTitle(host, '空应用行').textContent ?? ''
    expect(text, '未渲染业务时间').toContain('2026-12-10 05:23')
    expect(text, '微秒残留').not.toContain('827213')
    expect(text, '时区后缀残留').not.toContain('+08')
    app.unmount(); host.remove()
  })

  it('④可读名照常显示：应用与流程真名进 DOM', async () => {
    const { host, app } = await mountDone(); await flush()
    const spans = metaSpans(rowByTitle(host, '可读行'))
    expect(spans).toContain('应用：费用报销应用')
    expect(spans).toContain('流程：报销审批流程')
    app.unmount(); host.remove()
  })
})

describe('R520 已办行文案：反证（裸出 UUID、微秒、空串留白）', () => {
  beforeEach(() => { doneResponse = ROWS })

  it('⑤源码不再有裸 row.processName ?? \'—\' 直出', () => {
    expect(src, '裸出 processName 的旧写法回来了').not.toContain("row.processName ?? '—'")
    expect(src, '流程列又直接插值 processName').not.toMatch(/流程：{{s*row.processName/)
  })

  it('⑥不再有微秒：带微秒输入经格式化后无小数秒', () => {
    expect(formatBusinessDateTime('2026-12-10 05:23:15.827213')).not.toMatch(/\.\d{3,}/)
    expect(formatBusinessDateTime(MICROS)).not.toMatch(/\.\d{3,}/)
  })

  it('⑦空串不留白：源码用 || 回落，运行时应用列必有占位', async () => {
    expect(src, '空串不会被 ?? 兜住').not.toContain("row.applicationName ?? '—'")
    expect(src, '缺少空串回落').toContain("row.applicationName || '—'")
    const { host, app } = await mountDone(); await flush()
    for (const title of ['空应用行', '可读行']) {
      const appSpan = metaSpans(rowByTitle(host, title)).find((s) => s.startsWith('应用：')) ?? ''
      expect(appSpan.replace('应用：', '').trim(), '应用列留白：' + title).not.toBe('')
    }
    app.unmount(); host.remove()
  })
})
