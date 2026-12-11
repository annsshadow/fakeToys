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
import ts from 'typescript'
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

type DisplayFn = (raw?: string | null) => string
function jsOf(src: string): string {
  const script = src.match(/<script setup[^>]*>([\s\S]*?)<\/script>/)?.[1] ?? ''
  return ts.transpileModule(script, { compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext } }).outputText
}
function extractBlock(js: string, marker: string): string {
  const i = js.indexOf(marker)
  if (i < 0) return ''
  const open = js.indexOf('{', i)
  if (open < 0) return ''
  let depth = 0
  for (let p = open; p < js.length; p++) {
    if (js[p] === '{') depth++
    else if (js[p] === '}') { depth--; if (depth === 0) return js.slice(i, p + 1) }
  }
  return ''
}
function displayFn(src: string): DisplayFn | null {
  const js = jsOf(src)
  const labels = extractBlock(js, 'const APPROVAL_NAME_LABELS')
  const fn = extractBlock(js, 'function displayApplicationName(')
  if (!labels || !fn) return null
  return new Function(labels + ';\n' + fn + ';\nreturn displayApplicationName;')() as DisplayFn
}
function replaceOnce(src: string, from: string, to: string): string {
  const i = src.indexOf(from)
  if (i < 0) throw new Error('变异锚点不存在：' + from)
  return src.slice(0, i) + to + src.slice(i + from.length)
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

  it('⑦ 模板接线展示函数，不再是裸渲染', () => {
    expect(SRC).toContain('应用：{{ displayApplicationName(row.applicationName) }}')
    expect(SRC).not.toContain("应用：{{ row.applicationName || '—' }}")
    expect(SRC).toContain('function displayApplicationName(raw?: string | null): string')
  })
})

describe('R616 反证：内存源码变异必须判红（不写盘）', () => {
  it('① 改回裸渲染 → 判红', () => {
    const mutated = replaceOnce(SRC, '应用：{{ displayApplicationName(row.applicationName) }}', "应用：{{ row.applicationName || '—' }}")
    expect(mutated, '变异后应回到裸渲染').toContain("应用：{{ row.applicationName || '—' }}")
    expect(() => expect(mutated).toContain('应用：{{ displayApplicationName(row.applicationName) }}'), '改回裸渲染后守卫未判红').toThrow()
  })

  it('② 删除中文映射后 seed 键直出 → 判红', () => {
    const mutated = replaceOnce(SRC, "const APPROVAL_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }", 'const APPROVAL_NAME_LABELS: Record<string, string> = {}')
    const fn = displayFn(mutated)
    expect(fn?.('seed-approval-flow'), '变异后应直出机器键').toBe('seed-approval-flow')
    expect(() => expect(fn?.('seed-approval-flow')).toBe('审批流程'), '删映射后守卫未判红').toThrow()
  })

  it('③ 空值不回退（删空串拦截）→ 判红', () => {
    const mutated = replaceOnce(SRC, "  if (!key) return '—'\n", '')
    const fn = displayFn(mutated)
    expect(fn?.(''), '变异后空串应直出').toBe('')
    expect(() => expect(fn?.('')).toBe('—'), '去空串拦截后空串守卫未判红').toThrow()
    expect(() => expect(fn?.(undefined)).toBe('—'), '去空串拦截后 undefined 守卫未判红').toThrow()
    expect(() => expect(fn?.(null)).toBe('—'), '去空串拦截后 null 守卫未判红').toThrow()
  })
})
