// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R537（t163）：内容详情页 document 域字段诚实性。
 *
 * 真机问题：/content/detail/{id}?source=document 的文档概要在「栏目」「更新人」「更新时间」三行恒显示「—」。
 * - 栏目：document 域详情（GET /document/{id}）返回 category_id + category_name，没有 category / column；
 *   article 域（GET /cms/article/{id}）返回 category 中文名。故按 category_name → category → column 回落，
 *   任何情况下都不直出 category_id 裸 UUID。
 * - 更新人 / 更新时间：x_cms_data_document 表没有 update_time / update_person 列，document 域永远无值；
 *   两行保留「—」占位并在同一 dl 后追加说明行（仅 document 域），避免被误读为加载失败。
 *
 * 反证（必须判红）：① 去掉 category_name 优先级；② 拿 creator 冒充更新人；③ 说明行不再限定 document 域。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { formatBusinessDateTime } from '../utils/date'

const H = vi.hoisted(() => ({
  route: { params: { id: 'doc-1' } as Record<string, string>, query: { source: 'document' } as Record<string, string> },
  documentDetail: {} as Record<string, unknown>,
  articleDetail: {} as Record<string, unknown>,
}))

vi.mock('vue-router', () => ({ useRoute: () => H.route }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.startsWith('/document/') && path.includes('/review/audit')) {
        return Promise.resolve({ type: 'success', data: [], count: 0, size: 20 })
      }
      if (path.startsWith('/document/')) return Promise.resolve({ type: 'success', data: H.documentDetail })
      if (path.startsWith('/cms/article/')) return Promise.resolve({ type: 'success', data: H.articleDetail })
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
  },
  ApiError: class ApiError extends Error {
    status: number
    payload?: unknown
    constructor(message: string, status = 0, payload?: unknown) { super(message); this.name = 'ApiError'; this.status = status; this.payload = payload }
  },
  extractErrorMessage: (response: unknown) => {
    const r = response as { type?: unknown; message?: unknown } | null
    return r?.type === 'error' ? String(r.message ?? '') : ''
  },
  useSession: () => ({ state: { user: null } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      if (opts.enabled && opts.enabled.value === false) return
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e; data.value = null } finally { isLoading.value = false }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
}))

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentDetailView.vue')
const SRC = readFileSync(VIEW, 'utf8')

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() }
}

async function mountView() {
  const { default: View } = await import('./ContentDetailView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}

function ddFor(host: HTMLElement, label: string): string {
  const dt = Array.from(host.querySelectorAll('.kv dt')).find((el) => (el.textContent ?? '').trim() === label)
  if (!dt) throw new Error('找不到字段 ' + label)
  return (dt.nextElementSibling?.textContent ?? '').trim()
}

/** 从源码抽出某一行的 mustache 表达式（不执行模板，只执行表达式本身）。 */
function rowExpr(label: string, src = SRC): string {
  const m = src.match(new RegExp('<dt>' + label + '</dt><dd>\\{\\{ (.*?) \\}\\}</dd>'))
  if (!m) throw new Error('找不到「' + label + '」行表达式')
  return m[1]
}

function evalRow(label: string, detail: Record<string, unknown>, isDocumentSource: boolean, src = SRC): string {
  const fn = new Function('detail', 'isDocumentSource', 'formatBusinessDateTime', 'return (' + rowExpr(label, src) + ')')
  return String(fn(detail, isDocumentSource, formatBusinessDateTime))
}

function noteLine(src = SRC): string {
  const line = src.split('\n').find((l) => l.includes('data-testid="document-update-note"'))
  if (!line) throw new Error('找不到说明行')
  return line
}

/** 栏目必须优先取 category_name。 */
function guardCategoryNameFirst(src = SRC): void {
  const value = evalRow('栏目', { category_name: '研发文档', category: '旧栏目', column: '旧列' }, true, src)
  if (value !== '研发文档') throw new Error('栏目未优先使用 category_name：' + value)
}

/** 更新人不得取 creator / 其它非更新人来源。 */
function guardNoCreatorAsUpdater(src = SRC): void {
  const value = evalRow('更新人', { creator: 'p-1' }, true, src)
  if (value !== '—') throw new Error('更新人显示了非更新人来源：' + value)
}

/** 说明行只能出现在 document 域。 */
function guardNoteDomainOnly(src = SRC): void {
  if (!/v-if="isDocumentSource"/.test(noteLine(src))) throw new Error('说明行未限定 document 域')
}

const dropCategoryName = SRC.replace('detail.category_name ?? ', '')
const creatorAsUpdater = SRC.replace(/<dt>更新人<\/dt><dd>\{\{ .*? \}\}<\/dd>/, "<dt>更新人</dt><dd>{{ String(detail.creator ?? '—') }}</dd>")
const noteAlways = SRC.split('\n').map((l) => l.includes('document-update-note') ? l.replace('v-if="isDocumentSource"', 'v-if="true"') : l).join('\n')

beforeEach(() => {
  H.route = { params: { id: 'doc-1' }, query: { source: 'document' } }
  H.documentDetail = {}
  H.articleDetail = {}
})

describe('R537 内容详情页 document 域字段诚实性：正向', () => {
  it('①document 域栏目取 category_name，不取旧字段', async () => {
    H.documentDetail = { id: 'doc-1', title: '季度报告', category_name: '研发文档', category: '旧栏目', column: '旧列' }
    const { host, app } = await mountView()
    const text = host.textContent ?? ''
    expect(text, '栏目未显示 category_name').toContain('研发文档')
    expect(text, '仍显示旧 category').not.toContain('旧栏目')
    expect(text, '仍显示旧 column').not.toContain('旧列')
    app.unmount(); host.remove()
  })

  it('②article 域回落 category，更新人/更新时间原行为不变', async () => {
    H.route = { params: { id: 'a-1' }, query: {} }
    H.articleDetail = { title: '示例文章', content: '文章正文', category: '通知', editor: '王工', updateTime: '2026-12-09' }
    const { host, app } = await mountView()
    const text = host.textContent ?? ''
    expect(text).toContain('通知')
    expect(text).toContain('王工')
    expect(text).toContain('2026-12-09 00:00')
    expect(host.querySelector('[data-testid="document-update-note"]'), 'article 域不得出现文档域说明行').toBeNull()
    app.unmount(); host.remove()
  })

  it('③document 域显示说明行，article 域不显示', async () => {
    H.documentDetail = { id: 'doc-1', title: '季度报告' }
    const doc = await mountView()
    const note = doc.host.querySelector('[data-testid="document-update-note"]')
    expect(note, 'document 域缺说明行').not.toBeNull()
    expect(note?.getAttribute('role')).toBe('note')
    expect(note?.textContent).toContain('文档库不记录更新人与更新时间')
    doc.app.unmount(); doc.host.remove()

    H.route = { params: { id: 'a-1' }, query: {} }
    H.articleDetail = { title: '示例文章', category: '通知' }
    const art = await mountView()
    expect(art.host.querySelector('[data-testid="document-update-note"]')).toBeNull()
    art.app.unmount(); art.host.remove()
  })

  it('④不直出 category_id 裸 UUID', async () => {
    const uuid = '23057e93-a367-4c9b-b5aa-22a20287365c'
    H.documentDetail = { id: 'doc-1', title: '季度报告', category_id: uuid }
    const { host, app } = await mountView()
    expect(ddFor(host, '栏目')).toBe('—')
    expect(host.textContent ?? '').not.toContain(uuid)
    expect(SRC, '模板不得引用 category_id').not.toMatch(/detail\.category_id/)
    app.unmount(); host.remove()
  })

  it('⑤document 域更新人/更新时间恒占位「—」，不拿 creator/create_time 冒充', async () => {
    H.documentDetail = { id: 'doc-1', title: '季度报告', creator: 'p-1', create_time: '2026-12-01 10:00:00', updateTime: '2026-12-11 08:05:03.123456' }
    const { host, app } = await mountView()
    expect(ddFor(host, '更新人')).toBe('—')
    expect(ddFor(host, '更新时间')).toBe('—')
    const note = host.querySelector('[data-testid="document-update-note"]')
    expect(note?.textContent, '响应携带的时间必须标注为非文档库记录值').toContain('非文档库记录值')
    app.unmount(); host.remove()
  })

  it('⑥栏目兼容 category（article 形状）与 column（未知域形状）', () => {
    expect(evalRow('栏目', { category: '通知' }, false)).toBe('通知')
    expect(evalRow('栏目', { column: '栏目列' }, false)).toBe('栏目列')
    expect(evalRow('栏目', {}, false)).toBe('—')
  })
})

describe('R537 内容详情页 document 域字段诚实性：变异反证', () => {
  it('⑦去掉 category_name 优先级 → 判红', () => {
    expect(() => guardCategoryNameFirst(SRC)).not.toThrow()
    expect(dropCategoryName).not.toBe(SRC)
    expect(() => guardCategoryNameFirst(dropCategoryName)).toThrow(/栏目未优先使用 category_name：旧栏目/)
  })

  it('⑧拿 creator 冒充更新人 → 判红', () => {
    expect(() => guardNoCreatorAsUpdater(SRC)).not.toThrow()
    expect(creatorAsUpdater).not.toBe(SRC)
    expect(() => guardNoCreatorAsUpdater(creatorAsUpdater)).toThrow(/更新人显示了非更新人来源：p-1/)
  })

  it('⑨说明行不再限定 document 域 → 判红', () => {
    expect(() => guardNoteDomainOnly(SRC)).not.toThrow()
    expect(noteAlways).not.toBe(SRC)
    expect(() => guardNoteDomainOnly(noteAlways)).toThrow(/说明行未限定 document 域/)
  })
})
