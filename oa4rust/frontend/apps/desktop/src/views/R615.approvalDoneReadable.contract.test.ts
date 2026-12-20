// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R615 已办页应用列可读性（t236）：seed-approval-flow 机器键映射「审批流程」，
 * 空串/缺失回落「—」，未知与中文原值原样；正向含真实视图 DOM 挂载，反证只对内存源码变异、不写盘。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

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
const SRC = readFileSync(V, 'utf8')

const DONE_PATH = '/processplatform/assemble/surface/taskcompleted/list/my/paging/1/size/20'
const ROWS = [
  { id: 'row-seed', title: '机器键行', applicationName: 'seed-approval-flow', processName: '审批流程' },
  { id: 'row-empty', title: '空应用行', applicationName: '', processName: '流程甲' },
  { id: 'row-missing', title: '缺应用行', processName: '流程乙' },
  { id: 'row-unknown', title: '未知应用行', applicationName: 'custom-app', processName: '流程丙' },
  { id: 'row-chinese', title: '中文应用行', applicationName: '费用报销应用', processName: '报销审批流程' },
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
function appSpan(host: HTMLElement, title: string): string {
  return metaSpans(rowByTitle(host, title)).find((s) => s.startsWith('应用：')) ?? ''
}


describe('R615 已办应用列可读：正向（真实视图挂载）', () => {
  beforeEach(() => { doneResponse = ROWS })

  it('① seed-approval-flow 机器键渲染为「应用：审批流程」', async () => {
    const { host, app } = await mountDone(); await flush()
    expect(appSpan(host, '机器键行')).toBe('应用：审批流程')
    app.unmount(); host.remove()
  })

  it('② 空串应用名回落「应用：—」，不留空白', async () => {
    const { host, app } = await mountDone(); await flush()
    expect(appSpan(host, '空应用行')).toBe('应用：—')
    app.unmount(); host.remove()
  })

  it('③ 缺失应用名回落「应用：—」', async () => {
    const { host, app } = await mountDone(); await flush()
    expect(appSpan(host, '缺应用行')).toBe('应用：—')
    app.unmount(); host.remove()
  })

  it('④ 未知非空值原样保留，不隐藏真实数据', async () => {
    const { host, app } = await mountDone(); await flush()
    expect(appSpan(host, '未知应用行')).toBe('应用：custom-app')
    app.unmount(); host.remove()
  })

  it('⑤ 含中文的原值原样返回', async () => {
    const { host, app } = await mountDone(); await flush()
    expect(appSpan(host, '中文应用行')).toBe('应用：费用报销应用')
    app.unmount(); host.remove()
  })

  // t815：⑥ 已删（覆盖者 = ①-⑤ 的真挂载 DOM 断言 + typecheck 钉签名）。
})

// t815：反证①-③（内存源码变异 + ts 转译）已删除，覆盖者 = 外部注入证明（见 note 119）。
