// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
/**
 * R609：H5 草稿「继续编辑」回填契约。
 * 正向锁入口四件套、带参跳转、onLoad 消费 options.draft、title/data 回填与副标题对齐；
 * 行为级真执行 continueEdit 与 loadDraft；反证用源码变异证明断言不是空转。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = fileURLToPath(new URL('.', import.meta.url))
const mobileRoot = resolve(here, '../../..')
const read = (relative: string) => readFileSync(resolve(mobileRoot, relative), 'utf8')

const draft = read('src/pages/draft/draft.vue')
const start = read('src/pages/process/start.vue')

function fnOf(src: string, name: string): string {
  const hit = src.indexOf('function ' + name + '(')
  if (hit < 0) return ''
  const at = src.lastIndexOf('\n', hit) + 1
  const end = src.indexOf('\n}', at)
  return end < 0 ? '' : src.slice(at, end + 2)
}

function onLoadOf(src: string): string {
  const at = src.indexOf('onLoad(')
  if (at < 0) return ''
  const end = src.indexOf('\n})', at)
  return end < 0 ? '' : src.slice(at, end + 3)
}

function entryOf(src: string): string {
  const lines = src.split('\n')
  const label = lines.findIndex((line) => line.includes("'继续编辑草稿 ' + titleOf(row)"))
  if (label < 0) return ''
  let at = label
  while (at > 0 && !lines[at].includes('<view')) at -= 1
  const end = lines.findIndex((line, i) => i > label && line.includes('>继续编辑</view>'))
  return end < 0 ? '' : lines.slice(at, end + 1).join('\n')
}

function hasContinueEntry(src: string): boolean {
  const entry = entryOf(src)
  return (
    entry !== '' &&
    entry.includes('class="o2-cta-btn"') &&
    entry.includes('role="button"') &&
    entry.includes('tabindex="0"') &&
    entry.includes('@tap="continueEdit(row)"') &&
    entry.includes('@keydown.enter.prevent="continueEdit(row)"') &&
    entry.includes('@keydown.space.prevent="continueEdit(row)"')
  )
}

function continueEditNavigates(src: string): boolean {
  return fnOf(src, 'continueEdit').includes("uni.navigateTo({ url: '/pages/process/start?draft=' + encodeURIComponent(id) })")
}

function onLoadConsumesDraft(src: string): boolean {
  const body = onLoadOf(src)
  return (
    body.includes('const raw = options?.draft') &&
    body.includes("const draftId = String(Array.isArray(raw) ? raw[0] : (raw ?? ''))") &&
    body.includes('await loadProcesses()') &&
    body.includes('if (draftId) void loadDraft(draftId, {')
  )
}

function loadDraftBackfills(src: string): boolean {
  const body = fnOf(src, 'loadDraft') + fnOf(src, 'applyDraft')
  return (
    body.includes('await draftApi.get(id)') &&
    body.includes('ctx.title.value = draftTitle') &&
    body.includes('ctx.values.value = { ...ctx.values.value, ...draftValues }')
  )
}

function subtitleAligned(src: string): boolean {
  return src.includes('<view class="o2-subtitle">已保存的流程草稿，可继续编辑或删除</view>')
}

const stripTs = (code: string) =>
  code
    .replace('(row: DraftRow): void {', '(row) {')
    .replace('(id: string, ctx: DraftResumeContext): Promise<void> {', '(id, ctx) {')
    .replace('(draftProcessId: string, draftValues: Record<string, string>, ctx: DraftResumeContext): Promise<void> {', '(draftProcessId, draftValues, ctx) {')
    .replace('(res as { data?: unknown })', 'res')
    .replaceAll(' as Record<string, unknown>', '')
    .replace('const draftValues: Record<string, string> = {}', 'const draftValues = {}')

function runContinueEdit(src: string, idOf: (row: unknown) => string) {
  const navigations: string[] = []
  const toasts: string[] = []
  const uni = {
    navigateTo: (options: { url: string }) => navigations.push(options.url),
    showToast: (options: { title: string }) => toasts.push(options.title),
  }
  const fn = new Function('idOf', 'uni', stripTs(fnOf(src, 'continueEdit')) + '\nreturn continueEdit')(idOf, uni) as (row: unknown) => void
  return { fn, navigations, toasts }
}

async function runLoadDraft(src: string, processes: Array<{ id: string; name: string }>) {
  const loadedForms: string[] = []
  const title = { value: '' }
  const values = { value: {} as Record<string, string> }
  const selectedProcessId = { value: '' }
  const selectedProcessName = { value: '' }
  const draftNotice = { value: '' }
  const draftError = { value: '' }
  const draftApi = {
    get: async (_id: string) => ({ data: { title: '草稿标题', process: 'p1', data: { form: 'v1', amount: 3 } } }),
  }
  const loadBoundForm = async (id: string) => {
    loadedForms.push(id)
    values.value = { form: '', amount: '' }
  }
  const describeLoadError = (label: string, e: unknown) => label + '：' + (e instanceof Error ? e.message : String(e))
  const ctx = { processes: { value: processes }, title, values, selectedProcessId, selectedProcessName, draftNotice, draftError, loadBoundForm }
  const code = stripTs(fnOf(src, 'loadDraft')) + '\n' + stripTs(fnOf(src, 'applyDraft'))
  const loadDraft = new Function(
    'draftApi', 'describeLoadError',
    code + '\nreturn loadDraft',
  )(draftApi, describeLoadError) as (id: string, ctx: unknown) => Promise<void>
  await loadDraft('d1', ctx)
  return { title, values, selectedProcessId, draftNotice, draftError, loadedForms }
}

describe('R609 H5 草稿继续编辑回填', () => {
  it('① 草稿行「继续编辑」四件套齐全且文案走 titleOf', () => {
    expect(hasContinueEntry(draft)).toBe(true)
  })

  it('② continueEdit 带 draft id 跳转发起页', () => {
    expect(continueEditNavigates(draft)).toBe(true)
  })

  it('③ onLoad 读取 options.draft 并在流程清单加载后调 loadDraft', () => {
    expect(onLoadConsumesDraft(start)).toBe(true)
  })

  it('④ loadDraft 取草稿详情并回填标题与表单 data', () => {
    expect(loadDraftBackfills(start)).toBe(true)
  })

  it('⑤ 副标题与真实能力一致', () => {
    expect(subtitleAligned(draft)).toBe(true)
  })

  it('行为级 ① continueEdit 真执行：编码 id 并跳转；缺 id 只提示不跳转', () => {
    const ok = runContinueEdit(draft, () => 'abc/1')
    ok.fn({})
    expect(ok.navigations).toEqual(['/pages/process/start?draft=abc%2F1'])

    const missing = runContinueEdit(draft, () => '')
    missing.fn({})
    expect(missing.navigations).toEqual([])
    expect(missing.toasts).toEqual(['该草稿缺少标识，无法继续编辑'])
  })

  it('行为级 ② loadDraft 真执行：命中流程时回填标题并叠加 data', async () => {
    const result = await runLoadDraft(start, [{ id: 'p1', name: '流程一' }])
    expect(result.title.value).toBe('草稿标题')
    expect(result.values.value).toEqual({ form: 'v1', amount: '3' })
    expect(result.selectedProcessId.value).toBe('p1')
    expect(result.draftNotice.value).toContain('已按草稿记录选中流程')
    expect(result.loadedForms).toEqual(['p1'])
  })

  it('行为级 ③ loadDraft 真执行：流程不可发起时只提示，不加载表单', async () => {
    const result = await runLoadDraft(start, [])
    expect(result.draftNotice.value).toBe('已载入草稿，但草稿记录的流程当前不可发起，请重新选择流程')
    expect(result.loadedForms).toEqual([])
    expect(result.values.value).toEqual({})
  })

  it('反证 ① url 不带 query 必须失守', () => {
    const mutated = draft.replace(
      "uni.navigateTo({ url: '/pages/process/start?draft=' + encodeURIComponent(id) })",
      "uni.navigateTo({ url: '/pages/process/start' })",
    )
    expect(mutated).not.toBe(draft)
    expect(continueEditNavigates(mutated)).toBe(false)
    const run = runContinueEdit(mutated, () => 'abc')
    run.fn({})
    expect(run.navigations).toEqual(['/pages/process/start'])
  })

  it('反证 ② 删掉 onLoad 读 options.draft 的分支必须失守', () => {
    const branch = "  const raw = options?.draft\n  const draftId = String(Array.isArray(raw) ? raw[0] : (raw ?? '')).trim()\n  await loadProcesses()\n  if (draftId) void loadDraft(draftId, { processes, title, values, selectedProcessId, selectedProcessName, draftNotice, draftError, loadBoundForm })\n"
    const mutated = start.replace(branch, '  loadProcesses()\n')
    expect(mutated).not.toBe(start)
    expect(onLoadConsumesDraft(mutated)).toBe(false)
  })

  it('反证 ③ 去掉表单叠加必须失守', () => {
    const mutated = start.replace('  ctx.values.value = { ...ctx.values.value, ...draftValues }\n', '')
    expect(mutated).not.toBe(start)
    expect(loadDraftBackfills(mutated)).toBe(false)
  })
})
