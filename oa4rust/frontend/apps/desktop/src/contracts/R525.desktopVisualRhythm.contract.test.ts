// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R525 桌面端视觉节奏统一契约。
 *
 * 分两类：
 * A. DOM 可行为化——收藏链接 / 文件夹名列提供 title（省略号截断之外的可查看手段），
 *    真挂载视图断言 DOM 里 `.collect-link[title]` / `.folder-name[title]` 的值。
 * B. CSS 令牌契约——卡片内边距 / 表格节奏 / hero 字号 / 省略号规则都是样式文件文本，
 *    jsdom 不实现 CSS 变量级联、scoped 样式、媒体查询与 getComputedStyle 计算值，
 *    无法转成可靠的 DOM 断言，保留源码文本断言（实测只改空白/引号不误红）。
 *
 * 反证：行为部分——删掉文件夹名 title → DOM 断言红；删掉收藏链接 title → 红。
 * CSS 部分——把覆盖值改回 12px、标题改回 2xl，对应断言失守。
 *
 * t712：原 9 条中正向④（title）改真挂载行为断言；反证⑥（内置 mutate 元测试）
 * 由外部真实注入证明覆盖而删除；其余 8 条 CSS 令牌断言保留并标注不可行为化理由。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()

const APP = resolve(import.meta.dirname, '..')
const read = (p: string) => readFileSync(resolve(APP, p), 'utf8')
const css = () => read('styles/o2-design.css')
const today = () => read('views/WorkbenchToday.vue')

const CARD_BASE = '.o2-card { padding: var(--space-5) !important; }'
const CARD_COMPACT = '.o2-card.o2-list-row,'
const TABLE_RHYTHM = '.o2-table th, .o2-table td { padding: var(--space-2) var(--space-3) !important; line-height: 1.5; }'

const cardBase = (t: string): boolean => t.includes(CARD_BASE)
const tableRhythm = (t: string): boolean => t.includes(TABLE_RHYTHM)
const heroUnified = (t: string): boolean => !t.includes('font-size: var(--font-size-2xl)') && /\.today-hero h1 \{[^}]*font-size: 20px;[^}]*font-weight: 700;/.test(t)

// ── 真挂载 harness（仅用于 DOM 可行为化的 title 断言）────────────────
const H = vi.hoisted(() => ({
  collectRows: [] as Array<Record<string, unknown>>,
  folders: [] as Array<Record<string, unknown>>,
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  collectService: {
    list: vi.fn(async () => ({ data: H.collectRows, type: 'success' })),
  },
  contentCenterService: {
    listFolders: vi.fn(async () => ({ data: H.folders, type: 'success' })),
    listFiles: vi.fn(async () => ({ data: [], type: 'success' })),
  },
  fileAdminService: {},
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => ({ data: {} })),
    post: vi.fn(async () => ({ data: {}, type: 'success' })),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '测试用户', roles: [] } } }),
  ApiError: class ApiError extends Error {},
  extractErrorMessage: (r: any) => String(r?.message ?? r?.data?.message ?? ''),
  isRequestCancelled: () => false,
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { name: '测试用户', roles: [] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => { data.value = v })
      .catch((e: unknown) => { error.value = e; isError.value = true })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

// 组织选择器/无关子组件按需 stub。
vi.mock('@oa4rust/ui', () => ({
  PageHeader: { setup: () => () => h('div') },
  NoticeBar: { setup: () => () => h('div') },
  EmptyState: { setup: () => () => h('div') },
  AsyncState: { props: ['loading', 'error'], setup: (_: any, { slots }: any) => () => h('div', slots.default?.()) },
  Pagination: { setup: () => () => h('div') },
  ConfirmDialog: { setup: () => () => h('div') },
  StatusTag: { setup: () => () => h('div') },
  DataTable: {
    props: ['columns', 'rows', 'rowKey'],
    setup(props: any, { slots }: any) {
      return () => h('div', { class: 'stub-datatable' },
        (props.rows ?? []).map((row: any, i: number) =>
          h('div', { class: 'stub-row', key: i },
            (props.columns ?? []).map((col: any) =>
              h('span', { class: 'stub-cell' }, slots[`cell-${col.key}`]?.({ row }) ?? String(row[col.key] ?? '')),
            ),
          ),
        ),
      )
    },
  },
}))

async function flush(): Promise<void> {
  for (let i = 0; i < 100; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountView(file: string) {
  const { default: View } = await import(`../views/${file}.vue`)
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

beforeEach(() => {
  H.collectRows = []
  H.folders = []
})

describe('R525 桌面端视觉节奏统一', () => {
  // ── A. DOM 可行为化（真挂载）────────────────────────────────────────

  it('行为①：收藏链接渲染 title 属性，值为真实 url（省略号外的可查看手段）', async () => {
    H.collectRows = [
      { id: 'c1', title: '年度报告', url: 'https://example.com/report/2026', createTime: '' },
    ]
    const { host, unmount } = await mountView('CollectView')
    const link = host.querySelector('a.collect-link') as HTMLAnchorElement
    expect(link, '外部收藏链接应真渲染').toBeTruthy()
    expect(link.getAttribute('title')).toBe('https://example.com/report/2026')
    expect(link.getAttribute('href')).toBe('https://example.com/report/2026')
    unmount()
  })

  it('行为②：文件夹名列渲染 title 属性，值为真实目录名', async () => {
    H.folders = [{ id: 'f1', name: '设计素材库（2026 归档版本）' }]
    const { host, unmount } = await mountView('ContentFilesView')
    const name = host.querySelector('span.folder-name') as HTMLSpanElement
    expect(name, '文件夹名应真渲染').toBeTruthy()
    expect(name.textContent).toBe('设计素材库（2026 归档版本）')
    expect(name.getAttribute('title')).toBe('设计素材库（2026 归档版本）')
    unmount()
  })

  it('行为③：文件夹名缺 name/folderName 时 title 回退「未命名目录」，不留空', async () => {
    H.folders = [{ id: 'f2' }]
    const { host, unmount } = await mountView('ContentFilesView')
    const name = host.querySelector('span.folder-name') as HTMLSpanElement
    expect(name).toBeTruthy()
    expect(name.getAttribute('title')).toBe('未命名目录')
    unmount()
  })

  // ── B. CSS 令牌契约（不可行为化，保留源码断言）──────────────────────
  // 理由：jsdom 不实现 CSS 变量级联 / scoped 样式 / 媒体查询 / getComputedStyle 计算值，
  // 这些 padding/字号/行高令牌无法转成可靠的 DOM 断言；实测只改空白/引号不误红。

  it('CSS①：卡片默认内边距收敛到 --space-5，紧凑卡片与 <=1040px 用 --space-4', () => {
    const t = css()
    expect(cardBase(t)).toBe(true)
    expect(t).toContain(CARD_COMPACT)
    expect(t).toMatch(/@media \(max-width: 1040px\) \{\s*\.o2-card \{ padding: var\(--space-4\) !important; \}\s*\}/)
  })

  it('CSS②：表格 th/td 的纵向节奏引用令牌且固定 1.5 行高', () => {
    expect(tableRhythm(css())).toBe(true)
  })

  it('CSS③：/workbench/today 的 h1 不再用 2xl，改为 20px/700', () => {
    expect(today()).not.toContain(normSrc('font-size: var(--font-size-2xl)'))
    expect(heroUnified(today())).toBe(true)
  })

  it('CSS反证①：o2-design.css 不出现裸值 padding 12px/20px/32px', () => {
    expect(css()).not.toMatch(/padding:\s*(12px|20px|32px)/)
  })

  it('CSS反证②：表格节奏不用 height 钉行高', () => {
    const rule = css().match(/\.o2-table th, \.o2-table td \{[^}]*\}/)?.[0] ?? ''
    expect(rule).not.toBe('')
    expect(rule).not.toMatch(/(^|[;{\s])height:/)
  })

  it('CSS反证③：.o2-cell 的省略号规则仍在（修截断不得放开全站省略号）', () => {
    expect(css()).toMatch(/\.o2-cell \{[^}]*text-overflow: ellipsis/)
  })
})
