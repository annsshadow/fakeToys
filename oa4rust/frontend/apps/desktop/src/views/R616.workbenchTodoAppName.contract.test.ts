// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R616 待办应用列可读性（t239）：真机 /workbench/todo 的「应用：seed-approval-flow」机器键直出。
 * 展示语义须与 t234 displayApprovalName / t236 displayApprovalName 完全一致：
 * trim + 小写查表（seed-approval-flow→审批流程），空串/null/undefined→破折号，未知非空与中文原值原样。
 * 正向含真实视图 DOM 挂载；反证只对内存源码变异，不写盘。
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
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const V = resolve(import.meta.dirname, './WorkbenchTodo.vue')
const SRC = readFileSync(V, 'utf8')

const TODO_PATH = '/processplatform/assemble/surface/task/list/my/paging/1/size/20'
const ROWS = [
  { id: 'todo-seed', title: '机器键待办', work: 'w1', processName: '审批流程', taskStatus: 'processing', createTime: '2026-12-10 10:00', applicationName: 'seed-approval-flow' },
  { id: 'todo-empty', title: '空应用待办', work: 'w2', processName: '流程甲', taskStatus: 'processing', createTime: '2026-12-10 10:01', applicationName: '' },
  { id: 'todo-missing', title: '缺应用待办', work: 'w3', processName: '流程乙', taskStatus: 'processing', createTime: '2026-12-10 10:02' },
  { id: 'todo-null', title: '空值应用待办', work: 'w4', processName: '流程丙', taskStatus: 'processing', createTime: '2026-12-10 10:03', applicationName: null as unknown as string },
  { id: 'todo-unknown', title: '未知应用待办', work: 'w5', processName: '流程丁', taskStatus: 'processing', createTime: '2026-12-10 10:04', applicationName: 'custom-app' },
  { id: 'todo-chinese', title: '中文应用待办', work: 'w6', processName: '流程戊', taskStatus: 'processing', createTime: '2026-12-10 10:05', applicationName: '费用报销应用' },
]
let todoResponse: unknown[] = ROWS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => { calls.push({ verb: 'get', path }); if (path === TODO_PATH) return { data: { data: todoResponse } }; return { data: [] } }),
    post: vi.fn(async () => ({ data: [] })),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

async function mountTodo() {
  const { default: View } = await import('./WorkbenchTodo.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }
function rowByTitle(host: HTMLElement, title: string): HTMLElement {
  const rows = [...host.querySelectorAll('[data-testid="workbench-todo-row"]')] as HTMLElement[]
  const row = rows.find((r) => (r.querySelector('.o2-row-title')?.textContent ?? '').includes(title))
  if (!row) throw new Error('行未渲染：' + title)
  return row
}
function appSpan(host: HTMLElement, title: string): string {
  const row = rowByTitle(host, title)
  const spans = [...row.querySelectorAll('.o2-row-sub > span')].map((s) => (s.textContent ?? '').trim())
  return spans.find((s) => s.startsWith('应用：')) ?? ''
}


describe('R616 待办应用列可读：正向（真实视图挂载）', () => {
  beforeEach(() => { calls.length = 0; todoResponse = ROWS })

  it('① 真机形状 seed-approval-flow 渲染为「应用：审批流程」，其余列照常', async () => {
    const { host, app } = await mountTodo(); await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === TODO_PATH), '未调待办真端点').toBe(true)
    const row = rowByTitle(host, '机器键待办')
    expect(appSpan(host, '机器键待办')).toBe('应用：审批流程')
    expect(row.textContent ?? '', '标题列被牵连').toContain('机器键待办')
    expect(row.textContent ?? '', '创建时间列被牵连').toContain('2026-12-10 10:00')
    expect(row.querySelector('.o2-row-actions a, .o2-row-actions .o2-cta-link'), '详情入口被牵连').not.toBeNull()
    app.unmount(); host.remove()
  })

  it('② 空串应用名回落「应用：—」', async () => {
    const { host, app } = await mountTodo(); await flush()
    expect(appSpan(host, '空应用待办')).toBe('应用：—')
    app.unmount(); host.remove()
  })

  it('③ 缺失应用名回落「应用：—」', async () => {
    const { host, app } = await mountTodo(); await flush()
    expect(appSpan(host, '缺应用待办')).toBe('应用：—')
    app.unmount(); host.remove()
  })

  it('④ null 应用名回落「应用：—」', async () => {
    const { host, app } = await mountTodo(); await flush()
    expect(appSpan(host, '空值应用待办')).toBe('应用：—')
    app.unmount(); host.remove()
  })

  it('⑤ 未知非空值原样保留', async () => {
    const { host, app } = await mountTodo(); await flush()
    expect(appSpan(host, '未知应用待办')).toBe('应用：custom-app')
    app.unmount(); host.remove()
  })

  it('⑥ 中文原值原样保留', async () => {
    const { host, app } = await mountTodo(); await flush()
    expect(appSpan(host, '中文应用待办')).toBe('应用：费用报销应用')
    app.unmount(); host.remove()
  })

  // t816：⑦ 已删（覆盖者 = ①~⑥ 的挂载 DOM 断言 + typecheck 钉签名）。
})

// t816：反证①~③（内存源码变异 + ts 转译）已删除，覆盖者 = 外部注入证明（见 note 120）。
