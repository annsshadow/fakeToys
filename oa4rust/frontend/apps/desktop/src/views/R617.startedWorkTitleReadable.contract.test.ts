// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R617「我发起的审批」主标题可读性（t241）：work- 实例键不得拼进用户可见主文案。
 * 语义对齐 ApprovalCcView readableTitle：按空白切词 → isRawProcessKey 过滤 → displayTodoTitle。
 * 正向至少 3 条真实组件挂载 DOM 断言；反证只对内存源码变异，不写盘：
 * ① 去掉过滤直接用 displayTodoTitle ② 过滤恒等 ③ 只截 shortId 拼进主标题。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import ts from 'typescript'
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { displayTodoTitle, isRawProcessKey, shortId } from '../utils/processTitle'

const H = vi.hoisted(() => ({ works: [] as Record<string, unknown>[] }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.includes('/processplatform/service/processing/get/')) return Promise.resolve({ data: { tasks: [] }, type: 'success', message: '' })
      if (path.includes('/approval')) return Promise.resolve({ data: H.works, type: 'success', message: '' })
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: (path: string) => Promise.resolve({ data: path.includes('/work/list/my') ? H.works : { ok: true }, type: 'success', message: '' }),
    put: () => Promise.resolve({ data: {}, type: 'success', message: '' }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    Promise.resolve(opts.queryFn?.()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
}))

const VDIR = import.meta.dirname
const SRC = readFileSync(resolve(VDIR, 'StartedWorkView.vue'), 'utf8')
/** 原始键特征：后端内部前缀或 16 位以上 hex 片段。 */
const RAW_KEY = /work-|start:|s3-process-|[0-9a-f]{16,}/i

type Case = { title: string; processName: string; expected: string; why: string }
const CASES: Case[] = [
  { title: 'S3 运行闭环 work-1795178849834-ygxm7y', processName: '运行闭环', expected: 'S3 运行闭环', why: '真机形状：业务片段保留，实例键剥除' },
  { title: 'work-1795178849834-ygxm7y', processName: '', expected: '工作实例', why: '纯 work- 键：整体不可读时回退同仓可读名' },
  { title: '3f2a9c1e-8b7d-4a2e-9f10-2c3d4e5f6a7b', processName: '', expected: '流程任务', why: 'UUID：不直出原始键' },
  { title: '费用报销审批', processName: '', expected: '费用报销审批', why: '正常中文标题原样' },
  { title: 'work-1795178849834-ygxm7y', processName: '报销流程', expected: '报销流程', why: '标题全不可读时回落可读流程名' },
]

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./StartedWorkView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 80; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
async function settle(host: HTMLElement, n = 200): Promise<void> { void host; for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() } }
function rowList(host: HTMLElement): HTMLElement[] { return Array.from(host.querySelectorAll('[data-testid="started-work-row"]')) as HTMLElement[] }
function mainTitle(row: HTMLElement): string { return (row.querySelector('.work-title')?.textContent ?? '').trim() }

/** 挂载真实视图并返回每行主标题与副文本。 */
async function renderRows(works: Record<string, unknown>[]): Promise<{ titles: string[]; raws: string[] }> {
  H.works = works
  const { host, app } = await mountView()
  await settle(host)
  const rows = rowList(host)
  const titles = rows.map(mainTitle)
  const raws = rows.map((r) => (r.querySelector('.work-title-raw')?.textContent ?? '').trim())
  app.unmount(); host.remove()
  return { titles, raws }
}

function scriptOf(src: string): string { return src.match(/<script setup[^>]*>([\s\S]*?)<\/script>/)?.[1] ?? '' }
function jsOf(src: string): string { return ts.transpileModule(scriptOf(src), { compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext } }).outputText }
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
/** 从（可能被变异的）源码里取出 readableStartedTitle，并注入真实依赖。 */
function startedTitleFn(src: string): (title?: string, processName?: string) => string {
  const fn = extractBlock(jsOf(src), 'function readableStartedTitle(')
  if (!fn) throw new Error('readableStartedTitle 不存在')
  return new Function('displayTodoTitle', 'isRawProcessKey', 'shortId', fn + ';\nreturn readableStartedTitle;')(displayTodoTitle, isRawProcessKey, shortId)
}
function replaceOnce(src: string, from: string, to: string): string {
  const i = src.indexOf(from)
  if (i < 0) throw new Error('变异锚点不存在：' + from)
  return src.slice(0, i) + to + src.slice(i + from.length)
}

describe('R617 我发起主标题可读：正向（真实组件挂载 DOM）', () => {
  beforeEach(() => { H.works = [] })

  for (const c of CASES) {
    it('「' + c.title + '」→ ' + c.expected + '（' + c.why + '）', async () => {
      const { titles } = await renderRows([{ id: 'w-' + c.title.length + '-' + c.expected, title: c.title, processName: c.processName, createTime: '2026-12-10 09:00', workStatus: 'pending' }])
      expect(titles).toEqual([c.expected])
      expect(titles[0], '主标题仍含原始键：' + titles[0]).not.toMatch(RAW_KEY)
    })
  }

  it('折叠副文本保持原样：纯工作键仍以「流程 · 尾号」折叠，主标题不含键', async () => {
    const raw = 'work-1795178849834-ygxm7y'
    const { titles, raws } = await renderRows([{ id: 'w-raw', title: raw, createTime: '2026-12-10 09:00' }])
    expect(titles).toEqual(['工作实例'])
    expect(raws[0]).toMatch(/^流程 · /)
    expect(raws[0], '副文本应保留首尾便于追踪').toContain(raw.slice(0, 12))
  })

  it('源码接线：模板主标题调用 readableStartedTitle，不再裸用 displayTodoTitle', () => {
    expect(SRC).toContain('<span class="work-title">{{ readableStartedTitle(String(w.title ?? w.name ?? w.processName ?? \'\'), String(w.processName ?? \'\')) }}</span>')
    expect(SRC, '主标题仍裸用 displayTodoTitle').not.toContain('<span class="work-title">{{ displayTodoTitle(')
    expect(SRC).toContain('function readableStartedTitle(title?: string, processName?: string): string')
  })

  it('源码接线：aria-label 与其它列逐字未动', () => {
    expect(SRC).toContain(":aria-label=\"'催办 ' + displayTodoTitle(")
    expect(SRC).toContain(":aria-label=\"'抄送 ' + displayTodoTitle(")
    expect(SRC).toContain('class="work-title-raw">{{ foldRawKeySubtext(String(w.title ?? w.name ?? \'\')) }}')
    expect(SRC).toContain('{{ displayNodeName(w.currentActivity ?? w.activity ?? w.currentNode ?? w.nodeName) }}')
    expect(SRC).toContain('{{ statusLabel(workStatusOf(w)) }}')
    expect(SRC).toContain(':disabled="isWorkCompleted(w)"')
  })
})

describe('R617 反证：内存源码变异必须判红（不写盘）', () => {
  const MIXED = 'S3 运行闭环 work-1795178849834-ygxm7y'

  it('① 去掉过滤直接使用 displayTodoTitle → 判红', () => {
    const mutated = replaceOnce(SRC, "return displayTodoTitle(kept.join(' ') || title, processName)", 'return displayTodoTitle(title, processName)')
    const out = startedTitleFn(mutated)(MIXED)
    expect(out, '变异后应重新拼入原始键').toMatch(RAW_KEY)
    expect(() => expect(out).not.toMatch(RAW_KEY), '去掉过滤后守卫未判红').toThrow()
  })

  it('② 过滤函数改为恒等 → 判红', () => {
    const mutated = replaceOnce(SRC, '.filter((part) => !isRawProcessKey(part))', '.filter(() => true)')
    const out = startedTitleFn(mutated)(MIXED)
    expect(out, '变异后应保留机器片段').toMatch(RAW_KEY)
    expect(() => expect(out).not.toMatch(RAW_KEY), '恒等过滤后守卫未判红').toThrow()
  })

  it('③ 只截 shortId 拼进主标题 → 判红', () => {
    const mutated = replaceOnce(
      SRC,
      "const kept = (String(title ?? '').match(/\\S+/g) ?? []).filter((part) => !isRawProcessKey(part))",
      "const kept = (String(title ?? '').match(/\\S+/g) ?? []).map((part) => shortId(part))",
    )
    const out = startedTitleFn(mutated)(MIXED)
    expect(out, '截断后的键仍属原始键特征').toMatch(RAW_KEY)
    expect(() => expect(out).not.toMatch(RAW_KEY), '只截 shortId 后守卫未判红').toThrow()
  })
})
