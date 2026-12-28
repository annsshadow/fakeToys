// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R613 今日概览「待我处理」卡：值必须来自后端信封 count（真实总数），不得用当前页行数（每页 ≤20）伪装总数。
 * 根因：WorkbenchToday.vue 的 todos queryFn 只回数组，cards.todo 用 .length 当总数；
 *      后端 task/list/my/paging 已回 legacy_success(rows, COUNT(*), 0)，count 被整段丢弃。
 * 修复：queryFn 返回 { rows, total }，total = r?.data?.count ?? r?.data?.total ?? r?.total ?? r?.count（非数字→null），
 *      cards.todo 取 total；无 total 显示占位符「—」，绝不回退数组长度。
 * t231：真机后端是单信封 { data: [数组], count, type: "success" }（count 与 data 平级），
 *      历史三层回退全部落空 → 卡片显示「—」。故追加第四层根级 r?.count，并补真机形状用例；
 *      根级 count 与嵌套 data.count 同时存在时仍以嵌套（历史双信封口径）优先。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'WorkbenchToday.vue')
const SOURCE = readFileSync(VIEW, 'utf8')
const ENVELOPE_UTIL = resolve(VDIR, '../utils/pageEnvelope.ts')
const ENVELOPE_SOURCE = readFileSync(ENVELOPE_UTIL, 'utf8')
const TODOS_PATH = '/task/list/my/paging/1/size/20'

const H = vi.hoisted(() => ({
  todos: { data: { data: [] as unknown[], count: 0 } } as Record<string, unknown>,
  getCalls: [] as string[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      H.getCalls.push(path)
      if (path.includes('/task/list/my/paging')) return H.todos
      return { data: {} }
    }),
    post: vi.fn(async () => ({ data: [], type: 'success' })),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
  ApiError: class ApiError extends Error {
    status: number
    payload: unknown
    constructor(message: string, status = 0, payload?: unknown) {
      super(message)
      this.name = 'ApiError'
      this.status = status
      this.payload = payload
    }
  },
  extractErrorMessage: (resp: unknown) => {
    const r = resp as { message?: unknown; data?: { message?: unknown } } | null | undefined
    return String(r?.message ?? r?.data?.message ?? '')
  },
  isRequestCancelled: () => false,
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

beforeEach(() => {
  H.getCalls.length = 0
  H.todos = { data: { data: [], count: 0 } }
})

const rows = (n: number) => Array.from({ length: n }, (_, i) => ({ id: `task-${i}`, title: `待办 ${i}` }))

/** cards computed 里 todo 那一行——取值判据与三条反证的唯一锚点。 */
function todoValueLine(src: string): string {
  return (src.match(/^\s*todo: (?!\{)[^\n]*/m)?.[0] ?? '').trim()
}

/**
 * 取值表达式合格：来自 todos.data.value，经 todoCardValue 归一：
 * 有 total 用 total；缺 total 时只有**整页满**才给不等式 `20+`，否则 null（「—」）。
 * 绝不把 rows.length 当成精确总数。
 */
function valueExprOk(src: string): boolean {
  const line = todoValueLine(src)
  const helperOk =
    src.includes('function todoCardValue') &&
    src.includes('if (state.total !== null) return state.total') &&
    src.includes('state.rows.length >= TODO_PAGE_SIZE ? `${TODO_PAGE_SIZE}+` : null')
  return (
    line.includes('todos.data.value') &&
    line.includes('todoCardValue') &&
    !/rows\.length\s*[,)]/.test(line) &&
    !/:\s*\d+\s*,?\s*$/.test(line) &&
    helperOk
  )
}

/** queryFn 是否走统一拆包 unwrapPage，且拆包真源保留「信封 count 四层回退」。 */
function extractsEnvelopeCount(src: string): boolean {
  const start = src.indexOf("queryKey: ['r4', 'workbench', 'todos']")
  const end = src.indexOf("queryKey: ['r4', 'workbench', 'unread']")
  const todosBody = start >= 0 && end > start ? src.slice(start, end) : ''
  return (
    todosBody.includes('unwrapPage(response)') &&
    hasRootCountFallback(ENVELOPE_SOURCE) &&
    nestedCountFirst(ENVELOPE_SOURCE)
  )
}

/** 是否兜住了真机单信封的根级 count（count 与 data 数组平级，r.count）。 */
function hasRootCountFallback(src: string): boolean {
  return /root\.count/.test(src)
}

/** 根级 count 与嵌套 data.count 同时存在时，必须优先嵌套（嵌套是历史双信封口径）。 */
function nestedCountFirst(src: string): boolean {
  const nested = src.indexOf('rootData?.count')
  const root = src.indexOf('root.count')
  return nested >= 0 && root > nested
}

async function mountView() {
  const { default: View } = await import('./WorkbenchToday.vue')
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
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  const card = host.querySelector('[data-testid="today-card-todo"]')
  const valueEl = host.querySelector('[data-testid="today-card-todo"] .today-card-value')
  const text = (valueEl?.textContent ?? '').trim()
  const unmount = () => {
    app.unmount()
    host.remove()
  }
  return { host, card, valueEl, text, unmount }
}

describe('R613 今日概览待我处理卡：真实总数来自信封 count，不得用页内行数冒充', () => {
  it('①取值必须来自 total（不含 length、不写死）且 queryFn 返回 { rows, total }', () => {
    expect(todoValueLine(SOURCE), 'cards.todo 取值行缺失').toContain('todos.data.value')
    expect(valueExprOk(SOURCE), 'todo 卡必须取后端 total，不得回退当前页行数 .length').toBe(true)
    expect(SOURCE, '占位符「—」被删').toContain("{{ card.value ?? '—' }}")
    expect(SOURCE, 'queryFn 必须走统一拆包 unwrapPage').toContain('unwrapPage(response)')
    expect(ENVELOPE_SOURCE, '拆包真源必须返回 { rows, total } 结构').toMatch(/return\s*\{\s*rows:[^}]*total:/)
    expect(extractsEnvelopeCount(SOURCE), 'count 三层回退口径被改').toBe(true)
  })

  it('②行数 20 < count 137 → 卡片显示 137（真 DOM，旧实现显示 20 即红）', async () => {
    H.todos = { data: { data: rows(20), count: 137 } }
    const { text, host, unmount } = await mountView()
    expect(
      H.getCalls.some((p) => p.endsWith(TODOS_PATH)),
      '挂载后未调真端点',
    ).toBe(true)
    expect(host.querySelector('[data-testid="today-card-todo"]'), '待我处理卡片缺失').not.toBeNull()
    expect(text, '卡片必须显示后端真实总数 137').toBe('137')
    unmount()
  })

  it('③三层回退：data.total 与根 total 都能取到（count 缺失时逐层下探）', async () => {
    H.todos = { data: { data: rows(5), total: 88 } }
    const a = await mountView()
    expect(a.text, '第二层 data.total 未被采用').toBe('88')
    a.unmount()

    H.todos = { total: 99, data: { data: rows(3) } }
    const b = await mountView()
    expect(b.text, '第三层根 total 未被采用').toBe('99')
    b.unmount()
  })

  it('④count 缺失：整页满显示不等式「20+」，不足一页显示「—」；非数字仍「—」（真 DOM）', async () => {
    H.todos = { data: { data: rows(20) } }
    const a = await mountView()
    expect(a.text, '整页满且无 count 时必须显示不等式 20+').toBe('20+')
    expect(a.card?.querySelector('.placeholder'), '20+ 不是占位符').toBeNull()
    a.unmount()

    H.todos = { data: { data: rows(3) } }
    const c = await mountView()
    expect(c.text, '不足一页且无 count 时无法判断总数，必须显示占位符').toBe('—')
    expect(c.card?.querySelector('.placeholder'), '占位符样式类必须生效').not.toBeNull()
    expect(c.valueEl?.className ?? '', '占位符 class 必须挂在值节点上').toContain('placeholder')
    c.unmount()

    H.todos = { data: { data: rows(7), count: 'abc' } }
    const b = await mountView()
    expect(b.text, 'count 非数字时必须显示占位符').toBe('—')
    b.unmount()
  })

  it('⑤空数组但 count>0 也要如实显示 count（不得因无行显示 0 /「—」）', async () => {
    H.todos = { data: { data: [], count: 42 } }
    const { text, unmount } = await mountView()
    expect(text, '空页仍必须显示真实总数 42').toBe('42')
    unmount()
  })

  it('⑥服务端 error 信封经 guardEnvelope 抛错：错误横幅出现、卡片不显示任何数字（不得把行数当总数）', async () => {
    H.todos = { type: 'error', message: '服务端炸了', data: { data: rows(20) } }
    const { text, host, unmount } = await mountView()
    const alert = host.querySelector('[role="alert"]')
    expect(alert, '错误横幅未出现').not.toBeNull()
    expect(alert?.textContent ?? '', '错误文案应含服务端原文').toContain('服务端炸了')
    expect(text, '错误态卡片必须回到占位符').toBe('—')
    unmount()
  })

  it('反证①：取值改回数组长度后，valueExprOk 必须失守', () => {
    const line = todoValueLine(SOURCE)
    const regressed = SOURCE.replace(line, 'todo: todos.data.value ? (todos.data.value as any).rows.length : null,')
    expect(regressed, '替换未命中，反证无效').not.toBe(SOURCE)
    expect(valueExprOk(regressed), '反证①必须判红：改回 length 仍被当成合格实现').toBe(false)
  })

  it('反证②：删掉信封 count 提取（queryFn 只回数组）后，三层回退判据必须失守', () => {
    const body = SOURCE.slice(
      SOURCE.indexOf("queryKey: ['r4', 'workbench', 'todos']"),
      SOURCE.indexOf("queryKey: ['r4', 'workbench', 'unread']"),
    )
    const regressed = SOURCE.replace(
      body,
      "const todos = useQuery({ queryKey: ['r4', 'workbench', 'todos'], queryFn: async () => { const r: any = await workbenchService.listMyTodos(1, 20); const l = r?.data?.data ?? r?.data ?? []; return Array.isArray(l) ? l : [] } })\n",
    )
    expect(regressed, '替换未命中，反证无效').not.toBe(SOURCE)
    expect(extractsEnvelopeCount(regressed), '反证②必须判红：删掉 count 提取后仍被当成合格实现').toBe(false)
  })

  it('反证③：把 total 写死 20 后，valueExprOk 必须失守', () => {
    const line = todoValueLine(SOURCE)
    const regressed = SOURCE.replace(line, 'todo: 20,')
    expect(regressed, '替换未命中，反证无效').not.toBe(SOURCE)
    expect(valueExprOk(regressed), '反证③必须判红：写死 20 仍被当成合格实现').toBe(false)
  })

  it('⑦真机单信封形状 { data: [两条数组], count: 2 } → 卡片显示 2（t231 核心回归）', async () => {
    H.todos = { data: rows(2), count: 2, type: 'success' }
    const { text, host, unmount } = await mountView()
    expect(
      H.getCalls.some((p) => p.endsWith(TODOS_PATH)),
      '挂载后未调真端点',
    ).toBe(true)
    expect(host.querySelector('[data-testid="today-card-todo"]'), '待我处理卡片缺失').not.toBeNull()
    expect(text, '真机单信封下卡片必须显示根级 count 2，而不是「—」或行数').toBe('2')
    unmount()
  })

  it('⑧根级 count 与嵌套 data.count 同时存在 → 优先嵌套（历史双信封口径不回退）', async () => {
    H.todos = { data: { data: rows(3), count: 55 }, count: 99 }
    const { text, unmount } = await mountView()
    expect(text, '嵌套 data.count 必须优先于根级 count').toBe('55')
    unmount()
  })

  it('⑨真机单信封下 20 行 / count 137 → 显示 137（不得显示 20）', async () => {
    H.todos = { data: rows(20), count: 137, type: 'success' }
    const { text, unmount } = await mountView()
    expect(text, '真机单信封下必须显示真实总数 137').toBe('137')
    unmount()
  })

  it('反证④：删掉根级 root.count 回退后，真机单信封判据必须失守', () => {
    expect(hasRootCountFallback(ENVELOPE_SOURCE), '实现未兜住根级 count').toBe(true)
    expect(nestedCountFirst(ENVELOPE_SOURCE), '根级回退必须排在嵌套 count 之后').toBe(true)
    const regressed = ENVELOPE_SOURCE.replace(', root.count', '')
    expect(regressed, '替换未命中，反证无效').not.toBe(ENVELOPE_SOURCE)
    expect(hasRootCountFallback(regressed), '反证④必须判红：删掉根级 count 回退后仍被当成合格实现').toBe(false)
  })

  it('反证⑤：真机单信封形状下把取值改回 rows.length，valueExprOk 必须失守', () => {
    const line = todoValueLine(SOURCE)
    const regressed = SOURCE.replace(line, 'todo: todos.data.value ? todos.data.value.rows.length : null,')
    expect(regressed, '替换未命中，反证无效').not.toBe(SOURCE)
    expect(valueExprOk(regressed), '反证⑤必须判红：真机形状下改回 length 仍被当成合格实现').toBe(false)
  })
})
