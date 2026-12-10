// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R601：文档详情「文档概要」如实展示后端已返回的 publishTime。
 * 正向：行位与成对结构 / 取值 / 空值诚实 / 非文档来源不渲染 / 既有内容零改动；
 * 反证：取值改成 create_time、空值伪造固定日期、去掉 document 域限定 → 守卫必红。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { formatBusinessDateTime } from '../utils/date'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
  route: { params: { id: 'doc-1' } as Record<string, string>, query: { source: 'document' } as Record<string, string> },
  documentDetail: {} as Record<string, unknown>,
  articleDetail: {} as Record<string, unknown>,
}))

vi.mock('vue-router', () => ({ useRoute: () => H.route }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      if (path.startsWith('/document/') && path.includes('/review/audit')) return Promise.resolve({ type: 'success', data: [], count: 0, size: 20 })
      if (path.startsWith('/document/')) return Promise.resolve({ type: 'success', data: H.documentDetail })
      if (path.startsWith('/cms/article/')) return Promise.resolve({ type: 'success', data: H.articleDetail })
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: (path: string) => { H.calls.push({ verb: 'post', path }); return Promise.resolve({ type: 'success', data: {} }) },
    put: (path: string) => { H.calls.push({ verb: 'put', path }); return Promise.resolve({ type: 'success', data: {} }) },
    delete: (path: string) => { H.calls.push({ verb: 'delete', path }); return Promise.resolve({ type: 'success', data: {} }) },
    upload: (path: string) => { H.calls.push({ verb: 'post', path }); return Promise.resolve({ type: 'success', data: {} }) },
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
const A_OPEN = '<section class="o2-card summary-section" role="region" aria-label="文档概要">'
const B_OPEN = '<section class="o2-card body-section" role="region" aria-label="正文/数据">'
const PUBLISH_DD_LINE = SRC.split('\n').find((l) => l.includes('<dd') && l.includes('publishTime')) ?? ''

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

/** 从源码抽出「发布时间」行的 mustache 表达式。 */
function publishExpr(src = SRC): string {
  const m = src.match(/<dt[^>]*>发布时间<\/dt>\s*<dd[^>]*>\{\{ (.*?) \}\}<\/dd>/s)
  if (!m) throw new Error('找不到发布时间行')
  return m[1]
}

function evalPublish(detail: Record<string, unknown>, src = SRC): string {
  const fn = new Function('detail', 'formatBusinessDateTime', 'return (' + publishExpr(src) + ')')
  return String(fn(detail, formatBusinessDateTime))
}

/** 发布时间必须取 publishTime，不得取 create_time。 */
function guardPublishIsNotCreateTime(src = SRC): void {
  const v = evalPublish({ publishTime: '2026-12-11 08:05:03.123456', create_time: '2026-12-01 10:00:00' }, src)
  if (v !== '2026-12-11 08:05') throw new Error('发布时间未取 publishTime：' + v)
}

/** 空值/空串必须占位「—」，不得伪造也不得回退成创建时间。 */
function guardEmptyIsDash(src = SRC): void {
  for (const detail of [{}, { publishTime: '' }, { create_time: '2026-12-01 10:00:00' }]) {
    const v = evalPublish(detail, src)
    if (v !== '—') throw new Error('空值未诚实占位：' + v)
  }
}

function publishLines(src = SRC): string[] {
  return src.split('\n').filter((l) => (l.includes('<dt') && l.includes('发布时间')) || (l.includes('<dd') && l.includes('publishTime')))
}

/** 发布时间行只能出现在 document 域。 */
function guardDocumentOnly(src = SRC): void {
  const lines = publishLines(src)
  if (lines.length < 2) throw new Error('发布时间 dt/dd 未成对')
  for (const l of lines) if (!l.includes('v-if="isDocumentSource"')) throw new Error('发布时间行未限定 document 域：' + l.trim())
}

const createTimeAsPublish = SRC.replace(
  PUBLISH_DD_LINE,
  PUBLISH_DD_LINE.replace('detail.publishTime', 'detail.create_time').replace('formatBusinessDateTime(detail.publishTime)', 'formatBusinessDateTime(detail.create_time)'),
)
const fakeDateWhenEmpty = SRC.replace(
  "detail.publishTime ? formatBusinessDateTime(detail.publishTime) : '—'",
  "detail.publishTime ? formatBusinessDateTime(detail.publishTime) : '2026-01-01 00:00'",
)
const publishAlways = SRC.split('\n').map((l) => {
  if ((l.includes('<dt') && l.includes('发布时间')) || (l.includes('<dd') && l.includes('publishTime'))) return l.replace(' v-if="isDocumentSource"', '')
  return l
}).join('\n')

beforeEach(() => {
  H.calls.length = 0
  H.route = { params: { id: 'doc-1' }, query: { source: 'document' } }
  H.documentDetail = { id: 'doc-1', title: '季度报告', content: '正文内容', status: 'published', create_time: '2026-12-01 10:00:00', category_id: 'c-1', creator: 'p-1' }
  H.articleDetail = { title: '示例文章', content: '文章正文', category: '通知', editor: '王工', updateTime: '2026-12-09' }
})

describe('R601 文档详情发布时间：正向', () => {
  it('①源码：发布时间在创建时间之后、概要分区内，dt/dd 成对且限定 document 域', () => {
    const s = SRC.slice(SRC.indexOf(A_OPEN), SRC.indexOf(B_OPEN))
    const iCreate = s.indexOf('创建时间')
    const iPub = s.indexOf('发布时间')
    expect(iCreate).toBeGreaterThanOrEqual(0)
    expect(iPub).toBeGreaterThan(iCreate)
    expect(s).toContain('<dt v-if="isDocumentSource">发布时间</dt>')
    expect(PUBLISH_DD_LINE).toContain('detail.publishTime ? formatBusinessDateTime(detail.publishTime) :')
  })

  it('②document 域挂载：publishTime 微秒串按分钟精度进 DOM', async () => {
    H.documentDetail = { ...H.documentDetail, publishTime: '2026-12-11 08:05:03.123456' }
    const { host, app } = await mountView()
    expect(ddFor(host, '发布时间')).toBe('2026-12-11 08:05')
    expect(ddFor(host, '创建时间')).toBe('2026-12-01 10:00')
    app.unmount(); host.remove()
  })

  it('③空值诚实：缺失与空串都占位「—」，不回退成创建时间', async () => {
    const first = await mountView()
    expect(ddFor(first.host, '发布时间')).toBe('—')
    expect(ddFor(first.host, '创建时间')).toBe('2026-12-01 10:00')
    first.app.unmount(); first.host.remove()
    H.documentDetail = { ...H.documentDetail, publishTime: '' }
    const second = await mountView()
    expect(ddFor(second.host, '发布时间')).toBe('—')
    second.app.unmount(); second.host.remove()
  })

  it('④非文档来源不渲染发布时间行', async () => {
    H.route = { params: { id: 'a-1' }, query: {} }
    const { host, app } = await mountView()
    const labels = Array.from(host.querySelectorAll('.kv dt')).map((el) => (el.textContent ?? '').trim())
    expect(labels).not.toContain('发布时间')
    app.unmount(); host.remove()
  })

  it('⑤既有内容零改动：domain-note 原文、StatusTag、审核轨迹、操作入口仍在', () => {
    expect(SRC).toContain('文档库不记录更新人与更新时间；如需审计请查看下方审核轨迹。')
    expect(SRC).toContain('<StatusTag v-if="documentStatus" :status="documentStatus" />')
    expect(SRC).toContain('data-testid="review-audit-trail"')
    expect(SRC).toContain('@click="reload"')
    expect(SRC).toContain("'/content/documents'")
  })
})

describe('R601 文档详情发布时间：反证', () => {
  it('⑥取值改成 create_time → 取值守卫必红', () => {
    expect(() => guardPublishIsNotCreateTime(SRC)).not.toThrow()
    expect(() => guardPublishIsNotCreateTime(createTimeAsPublish)).toThrow()
  })

  it('⑦空值伪造固定日期 → 空值守卫必红', () => {
    expect(() => guardEmptyIsDash(SRC)).not.toThrow()
    expect(() => guardEmptyIsDash(fakeDateWhenEmpty)).toThrow()
  })

  it('⑧非文档来源也渲染 → 域守卫必红', () => {
    expect(() => guardDocumentOnly(SRC)).not.toThrow()
    expect(() => guardDocumentOnly(publishAlways)).toThrow()
  })
})

describe('R601 文档详情发布时间：snake_case 回归（真机失败复现）', () => {
  /** 真实后端只给 snake_case 时也必须渲染；两个键并存时以 publish_time 为准。 */
  function guardSnakeCaseFirst(src = SRC): void {
    const only = evalPublish({ publish_time: '2026-12-10 21:41:46.34207' }, src)
    if (only !== '2026-12-10 21:41') throw new Error('snake_case publish_time 未渲染：' + only)
    const both = evalPublish({ publish_time: '2026-12-10 21:41:46.34207', publishTime: '2026-12-11 08:05:03.123456' }, src)
    if (both !== '2026-12-10 21:41') throw new Error('两个键并存时未优先 publish_time：' + both)
  }

  it('⑨只给 snake_case publish_time：必须渲染该时间（真机失败回归）', async () => {
    H.documentDetail = { ...H.documentDetail, publish_time: '2026-12-10 21:41:46.34207' }
    const { host, app } = await mountView()
    expect(ddFor(host, '发布时间')).toBe('2026-12-10 21:41')
    app.unmount(); host.remove()
  })

  it('⑩只给 camelCase publishTime：仍渲染（兼容保留）', async () => {
    H.documentDetail = { ...H.documentDetail, publishTime: '2026-12-11 08:05:03.123456' }
    const { host, app } = await mountView()
    expect(ddFor(host, '发布时间')).toBe('2026-12-11 08:05')
    app.unmount(); host.remove()
  })

  it('⑪两个键都缺失或空串：显示「—」，不回退成创建时间', async () => {
    const first = await mountView()
    expect(ddFor(first.host, '发布时间')).toBe('—')
    expect(ddFor(first.host, '创建时间')).toBe('2026-12-01 10:00')
    first.app.unmount(); first.host.remove()
    H.documentDetail = { ...H.documentDetail, publish_time: '', publishTime: '' }
    const second = await mountView()
    expect(ddFor(second.host, '发布时间')).toBe('—')
    second.app.unmount(); second.host.remove()
  })

  it('⑫反证：取键改回只认 camelCase → snake_case 回归用例必红', () => {
    expect(() => guardSnakeCaseFirst(SRC)).not.toThrow()
    const camelCaseOnly = SRC.replace('detail.publish_time ? formatBusinessDateTime(detail.publish_time) : ', '')
    expect(() => guardSnakeCaseFirst(camelCaseOnly)).toThrow()
  })
})

describe('R601 文档详情栏目：空串回落（真机空白单元格复现）', () => {
  function categoryExpr(src = SRC): string {
    const m = src.match(/<dt>栏目<\/dt><dd>\{\{ (.*?) \}\}<\/dd>/)
    if (!m) throw new Error('找不到栏目行')
    return m[1]
  }

  function evalCategory(detail: Record<string, unknown>, src = SRC): string {
    const fn = new Function('detail', 'return (' + categoryExpr(src) + ')')
    return String(fn(detail))
  }

  /** 空串/纯空白必须回落「—」；有值原样显示且不经时间格式化。 */
  function guardCategoryEmptyIsDash(src = SRC): void {
    for (const detail of [{ category_name: '' }, { category_name: '   ' }, { category_name: '　' }, { category: '' }, { column: '' }]) {
      const v = evalCategory(detail, src)
      if (v !== '—') throw new Error('栏目空值未回落「—」：' + JSON.stringify(v))
    }
    const named = evalCategory({ category_name: '研发文档', category: '旧栏目' }, src)
    if (named !== '研发文档') throw new Error('栏目有值未原样显示：' + named)
    const raw = evalCategory({ category_name: '2026-12-10 21:41:46' }, src)
    if (raw !== '2026-12-10 21:41:46') throw new Error('栏目被当作时间格式化：' + raw)
  }

  it('⑬category_name 为空串/空白：栏目必须显示「—」而不是空白', () => {
    expect(() => guardCategoryEmptyIsDash(SRC)).not.toThrow()
  })

  it('⑭反证：兜底改回纯 ?? → 栏目回归用例必红', () => {
    expect(() => guardCategoryEmptyIsDash(SRC)).not.toThrow()
    const plainNullish = SRC.replace(").trim() || '—'", ')')
    expect(() => guardCategoryEmptyIsDash(plainNullish)).toThrow()
  })
})
