// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R615 已办页应用列可读性（t236）：seed-approval-flow 机器键映射「审批流程」，
 * 空串/缺失回落「—」，未知与中文原值原样；正向含真实视图 DOM 挂载，反证只对内存源码变异、不写盘。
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

type DisplayFn = (raw?: string) => string
function jsOf(src: string): string {
  const script = src.match(/<script setup[^>]*>([\s\S]*?)<\/script>/)?.[1] ?? ''
  return ts.transpileModule(script, {
    compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext },
  }).outputText
}
function extractBlock(js: string, marker: string): string {
  const i = js.indexOf(marker)
  if (i < 0) return ''
  const open = js.indexOf('{', i)
  if (open < 0) return ''
  let depth = 0
  for (let p = open; p < js.length; p++) {
    if (js[p] === '{') depth++
    else if (js[p] === '}') {
      depth--
      if (depth === 0) return js.slice(i, p + 1)
    }
  }
  return ''
}
function displayFn(src: string): DisplayFn | null {
  const js = jsOf(src)
  const labels = extractBlock(js, 'const APPROVAL_NAME_LABELS')
  const fn = extractBlock(js, 'function displayApprovalName(')
  if (!labels || !fn) return null
  return new Function(labels + ';\n' + fn + ';\nreturn displayApprovalName;')() as DisplayFn
}
function replaceOnce(src: string, from: string, to: string): string {
  const i = src.indexOf(from)
  if (i < 0) throw new Error('变异锚点不存在：' + from)
  return src.slice(0, i) + to + src.slice(i + from.length)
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

  it('⑥ 模板接线本地展示函数，不再直出 row.applicationName', () => {
    expect(SRC).toContain('应用：{{ applicationLabel(row) }}')
    expect(SRC).not.toContain('应用：{{ row.applicationName')
    expect(SRC).toContain('function displayApprovalName(raw?: string): string')
    expect(SRC).toContain('function applicationLabel(row: DoneRow): string')
  })
})

describe('R615 反证：内存源码变异必须判红（不写盘）', () => {
  it('① 删除中文映射后 seed 键直出 → 判红', () => {
    const mutated = replaceOnce(SRC, "const APPROVAL_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }", 'const APPROVAL_NAME_LABELS: Record<string, string> = {}')
    const fn = displayFn(mutated)
    expect(fn?.('seed-approval-flow'), '变异后应直出机器键').toBe('seed-approval-flow')
    expect(() => expect(fn?.('seed-approval-flow')).toBe('审批流程'), '删映射后守卫未判红').toThrow()
  })

  it('② 去掉空串拦截（改回直出）→ 判红', () => {
    const mutated = replaceOnce(SRC, "  if (!key) return '—'\n", '')
    const fn = displayFn(mutated)
    expect(fn?.(''), '变异后空串应直出').toBe('')
    expect(() => expect(fn?.('')).toBe('—'), '去空串拦截后守卫未判红').toThrow()
    expect(() => expect(fn?.(undefined)).toBe('—'), '去空串拦截后缺失值守卫未判红').toThrow()
  })

  it('③ 把未知值强制替换成破折号 → 判红', () => {
    const mutated = replaceOnce(SRC, 'return APPROVAL_NAME_LABELS[key] ?? value', "return APPROVAL_NAME_LABELS[key] ?? '—'")
    const fn = displayFn(mutated)
    expect(fn?.('custom-app'), '变异后未知值应被替换').toBe('—')
    expect(() => expect(fn?.('custom-app')).toBe('custom-app'), '未知值替换后守卫未判红').toThrow()
    expect(() => expect(fn?.('报销审批流程')).toBe('报销审批流程'), '中文值替换后守卫未判红').toThrow()
  })
})
