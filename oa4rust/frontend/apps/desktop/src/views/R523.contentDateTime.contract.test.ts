// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R523（t129）：内容详情页与内容审核列表页的时间戳统一走 utils/date.ts 的
 * formatBusinessDateTime（YYYY-MM-DD HH:mm），不再直出后端原始串（曾出现微秒
 * '2026-12-10 09:12:18.500055'）。空值回落「—」，绝不渲染 Invalid Date。
 * 四个渲染点：ContentDetailView.vue 更新时间 / 创建时间 / 审核轨迹时间，
 * ContentReviewView.vue 审核列表时间列。
 * 反证：把任一处改回 String(...) 直出，⑦–⑩ 或运行时文本断言必红。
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
  auditRows: [] as Array<Record<string, unknown>>,
}))

vi.mock('vue-router', () => ({ useRoute: () => H.route }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.includes('/review/audit')) return Promise.resolve({ type: 'success', data: H.auditRows, count: H.auditRows.length, size: 20 })
      if (path.startsWith('/document/')) return Promise.resolve({ type: 'success', data: H.documentDetail })
      if (path.startsWith('/cms/article/')) return Promise.resolve({ type: 'success', data: {} })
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
const detailSrc = (): string => readFileSync(resolve(VDIR, 'ContentDetailView.vue'), 'utf8')
const reviewSrc = (): string => readFileSync(resolve(VDIR, 'ContentReviewView.vue'), 'utf8')
const MICRO = '2026-12-10 09:12:18.500055'

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() }
}

async function mountDetail() {
  const { default: View } = await import('./ContentDetailView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}

beforeEach(() => {
  H.route = { params: { id: 'doc-1' }, query: { source: 'document' } }
  H.documentDetail = {}
  H.auditRows = []
})

describe('R523 内容域时间戳格式化：正向', () => {
  it('①详情页更新时间引用 formatBusinessDateTime 且带「—」回落', () => {
    const s = detailSrc()
    expect(s, '未引入统一日期工具').toContain("import { formatBusinessDateTime } from '../utils/date'")
    expect(s, '更新时间未格式化').toContain("formatBusinessDateTime(detail.updateTime || detail.time)")
    expect(s, '更新时间缺空值回落').toContain("detail.updateTime || detail.time ? formatBusinessDateTime(detail.updateTime || detail.time) : '—'")
  })

  it('②详情页创建时间引用 formatBusinessDateTime 且带「—」回落', () => {
    expect(detailSrc(), '创建时间未格式化').toContain("detail.create_time || detail.createTime ? formatBusinessDateTime(detail.create_time || detail.createTime) : '—'")
  })

  it('③审核轨迹时间引用 formatBusinessDateTime 且带「—」回落', () => {
    expect(detailSrc(), '轨迹时间未格式化').toContain("时间：{{ row.createTime ? formatBusinessDateTime(row.createTime) : '—' }}")
  })

  it('④审核列表时间列引用 formatBusinessDateTime 且带「—」回落', () => {
    const s = reviewSrc()
    expect(s, '审核列表未引入统一日期工具').toContain("import { formatBusinessDateTime } from '../utils/date'")
    expect(s, '审核列表时间列未格式化').toContain("<td>{{ row.create_time ? formatBusinessDateTime(row.create_time) : '—' }}</td>")
  })

  it('⑤带微秒的后端串经函数输出 YYYY-MM-DD HH:mm（微秒被截掉）', () => {
    expect(formatBusinessDateTime(MICRO)).toBe('2026-12-10 09:12')
    expect(formatBusinessDateTime('2026-12-01 10:00:00')).toBe('2026-12-01 10:00')
  })

  it('⑥空值与非法值不产生 Invalid Date，空值由模板回落「—」', () => {
    expect(formatBusinessDateTime('')).not.toContain('Invalid Date')
    expect(formatBusinessDateTime('not-a-date')).not.toContain('Invalid Date')
    expect(formatBusinessDateTime(undefined)).not.toContain('Invalid Date')
  })

  it('⑦运行时：详情页三处时间均为分钟精度，DOM 中无秒与微秒原文', async () => {
    H.documentDetail = { id: 'doc-1', title: '季度报告', content: '正文', status: 'published', create_time: MICRO, updateTime: '2026-12-11 08:05:03.123456', category_id: 'c-1', creator: 'p-1' }
    H.auditRows = [{ id: 'a-1', action: 'publish', opinion: '同意发布', operatorName: '王审核', createTime: '2026-12-10 13:45:30.000001' }]
    const { host, app } = await mountDetail()
    const text = host.textContent ?? ''
    expect(text, '创建时间未进 DOM').toContain('2026-12-10 09:12')
    expect(text, '更新时间未进 DOM').toContain('2026-12-11 08:05')
    expect(text, '轨迹时间未进 DOM').toContain('2026-12-10 13:45')
    expect(text, '仍残留秒级原文').not.toMatch(/\d{2}:\d{2}:\d{2}/)
    for (const raw of ['.500055', '.123456', '.000001']) expect(text, '仍残留微秒：' + raw).not.toContain(raw)
    app.unmount(); host.remove()
  })

  it('⑧运行时：详情缺时间字段时回落「—」，不渲染 undefined/Invalid Date', async () => {
    H.documentDetail = { id: 'doc-2', title: '无时间文档' }
    const { host, app } = await mountDetail()
    const text = host.textContent ?? ''
    expect(text).toContain('更新时间')
    expect(text).toContain('—')
    expect(text).not.toContain('undefined')
    expect(text).not.toContain('Invalid Date')
    app.unmount(); host.remove()
  })
})

describe('R523 内容域时间戳格式化：反证', () => {
  it('⑨详情页不再直出创建时间原始串', () => {
    expect(detailSrc()).not.toContain("String(detail.create_time ?? detail.createTime ?? '—')")
  })

  it('⑩详情页不再直出审核轨迹时间原始串', () => {
    expect(detailSrc()).not.toContain("String(row.createTime ?? '—')")
  })

  it('⑪审核列表时间列不再直出原始串', () => {
    expect(reviewSrc()).not.toContain("String(row.create_time ?? '—')")
  })

  it('⑫格式化输出不含微秒小数（若函数退化为原文透传本断言必红）', () => {
    expect(formatBusinessDateTime(MICRO)).not.toMatch(/\.\d+/)
    expect(formatBusinessDateTime(MICRO)).not.toBe(MICRO)
  })
})
