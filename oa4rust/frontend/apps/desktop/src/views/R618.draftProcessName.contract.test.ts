// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R618 草稿箱流程名可读性（t243）：真机 /approval/draft 的「流程名：seed-approval-flow」机器键直出。
 * 展示语义须与 t234/t236/t239 完全一致：
 * trim + 小写查表（seed-approval-flow→审批流程），空串/null/undefined→破折号，未知非空与中文原值原样。
 * draftProcessName 的字段优先级与空值占位「—」保持原样，displayDraftProcessName 只做外层展示。
 * 正向含真实视图 DOM 挂载；反证只对内存源码变异，不写盘。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import ts from 'typescript'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

vi.mock('vue-router', () => ({ useRouter: () => ({ push: () => {} }) }))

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

const V = resolve(import.meta.dirname, './DraftBoxView.vue')
const SRC = readFileSync(V, 'utf8')

const DRAFT_PATH = '/processplatform/assemble/surface/draft/list/my/paging/1/size/20'
const ROWS = [
  { id: 'd-seed', title: '机器键草稿', processName: 'seed-approval-flow', createTime: '2026-12-10 09:44:13.727996+08', status: 'draft' },
  { id: 'd-empty', title: '空流程草稿', processName: '', createTime: '2026-12-10 09:45', status: 'draft' },
  { id: 'd-missing', title: '缺流程草稿', createTime: '2026-12-10 09:46', status: 'started' },
  { id: 'd-null', title: '空值流程草稿', processName: null as unknown as string, createTime: '2026-12-10 09:47', status: 'draft' },
  { id: 'd-unknown', title: '未知流程草稿', processName: 'custom-process', createTime: '2026-12-10 09:48', status: 'draft' },
  { id: 'd-chinese', title: '中文流程草稿', processName: '费用报销流程', createTime: '2026-12-10 09:49', status: 'draft' },
]
let draftResponse: unknown[] = ROWS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => { calls.push({ verb: 'get', path }); return { data: {} } }),
    post: vi.fn(async (path: string) => {
      calls.push({ verb: 'post', path })
      if (path === DRAFT_PATH) return { data: draftResponse, count: draftResponse.length }
      return { data: [] }
    }),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  extractErrorMessage: (r: unknown) => String((r as { message?: string })?.message ?? ''),
}))

async function mountBox() {
  const { default: View } = await import('./DraftBoxView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }
function rowByTitle(host: HTMLElement, title: string): HTMLElement {
  const rows = [...host.querySelectorAll('tbody tr')] as HTMLElement[]
  const row = rows.find((r) => (r.querySelector('td')?.textContent ?? '').includes(title))
  if (!row) throw new Error('行未渲染：' + title)
  return row
}
function processCell(host: HTMLElement, title: string): string {
  const row = rowByTitle(host, title)
  return (row.querySelectorAll('td')[1]?.textContent ?? '').trim()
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
  const labels = extractBlock(js, 'const DRAFT_PROCESS_NAME_LABELS')
  const fn = extractBlock(js, 'function displayDraftProcessName(')
  if (!labels || !fn) return null
  return new Function(labels + ';\n' + fn + ';\nreturn displayDraftProcessName;')() as DisplayFn
}
function replaceOnce(src: string, from: string, to: string): string {
  const i = src.indexOf(from)
  if (i < 0) throw new Error('变异锚点不存在：' + from)
  return src.slice(0, i) + to + src.slice(i + from.length)
}

describe('R618 草稿箱流程名可读：正向（真实视图挂载）', () => {
  beforeEach(() => { calls.length = 0; draftResponse = ROWS })

  it('① 真机形状 seed-approval-flow 渲染为「审批流程」，机器键不再直出，其余列照常', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(calls.some((c) => c.verb === 'post' && c.path === DRAFT_PATH), '未调草稿真端点').toBe(true)
    const row = rowByTitle(host, '机器键草稿')
    expect(processCell(host, '机器键草稿')).toBe('审批流程')
    expect(row.textContent ?? '', '机器键仍直出').not.toContain('seed-approval-flow')
    expect(row.textContent ?? '', '标题列被牵连').toContain('机器键草稿')
    expect(row.textContent ?? '', '创建时间列被牵连').toContain('2026-12-10 09:44')
    expect(row.textContent ?? '', '状态列被牵连').toContain('草稿')
    app.unmount(); host.remove()
  })

  it('② 空串流程名回落「—」', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '空流程草稿')).toBe('—')
    app.unmount(); host.remove()
  })

  it('③ 缺失流程名回落「—」', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '缺流程草稿')).toBe('—')
    app.unmount(); host.remove()
  })

  it('④ null 流程名回落「—」', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '空值流程草稿')).toBe('—')
    app.unmount(); host.remove()
  })

  it('⑤ 未知非空值原样保留', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '未知流程草稿')).toBe('custom-process')
    app.unmount(); host.remove()
  })

  it('⑥ 中文原值原样保留', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '中文流程草稿')).toBe('费用报销流程')
    app.unmount(); host.remove()
  })
})

describe('R618 草稿箱流程名可读：接线', () => {
  it('⑦ 模板包装展示函数，draftProcessName 字段优先级与空值占位逐字保留', () => {
    expect(SRC).toContain('<template #cell-processName="{ row }">{{ displayDraftProcessName(draftProcessName(row)) }}</template>')
    expect(SRC).not.toContain('<template #cell-processName="{ row }">{{ draftProcessName(row) }}</template>')
    expect(SRC).toContain('function displayDraftProcessName(raw?: string | null): string')
    expect(SRC).toContain("const raw = String(row.processName ?? row.xprocessName ?? '').trim()")
    expect(SRC).toContain("return raw || '—'")
  })
})

describe('R618 反证：内存源码变异必须判红（不写盘）', () => {
  it('① 改回裸渲染 → 判红', () => {
    const mutated = replaceOnce(SRC, '{{ displayDraftProcessName(draftProcessName(row)) }}', '{{ draftProcessName(row) }}')
    expect(mutated, '变异后应回到裸渲染').toContain('<template #cell-processName="{ row }">{{ draftProcessName(row) }}</template>')
    expect(() => expect(mutated).toContain('{{ displayDraftProcessName(draftProcessName(row)) }}'), '改回裸渲染后守卫未判红').toThrow()
  })

  it('② 删除中文映射后 seed 键直出 → 判红', () => {
    const mutated = replaceOnce(SRC, "const DRAFT_PROCESS_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }", 'const DRAFT_PROCESS_NAME_LABELS: Record<string, string> = {}')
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
