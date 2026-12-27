// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R4 五领域页面内容实质契约（P1-01 今日概览 / P2-01 待我审批）。
 * 用户核心诉求：菜单划分 + 板块内容可用，点进五领域菜单不再看到旧混杂巨页。
 *
 * 断言可失败：篡改视图门面调用、角色裁剪或路由 component 即变红。
 * 行为化说明（note 159 收口）：
 *  - 视图渲染 / 四角色裁剪 / 门面调用 / 三件套 / 无表单流转 → 真挂载 DOM + 调用级断言（可证伪行为）。
 *  - main.ts 路由装配（component 指向 / redirect 作废）→ 保留配置源码断言，但用容忍空白/引号的正则：
 *    main.ts 入口 import 即启动整个 app、routes 内联未 export，createApp 挂载范式不适用。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  roles: ['admin'] as string[],
  facadeCalls: [] as string[],
  apiCalls: [] as string[],
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { name: '测试用户', roles: H.roles } } }),
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => { H.apiCalls.push(path); return { data: { data: [], count: 0 } } }),
    post: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '测试用户', roles: H.roles } } }),
}))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown); const error = ref(null as unknown)
    const isLoading = ref(false); const isError = ref(false)
    Promise.resolve(opts.queryFn()).then((v) => { data.value = v }).catch((e) => { error.value = e; isError.value = true })
    return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))
vi.mock('@oa4rust/ui', () => ({
  AsyncState: { props: ['error'], setup(_p: any, { slots }: any) { return () => h('div', slots.default?.()) } },
  NoticeBar: { props: ['text'], setup(p: any) { return () => h('span', p.text) } },
  PageHeader: { props: ['title'], setup(p: any) { return () => h('h1', p.title) } },
  EmptyState: { props: ['title'], setup(p: any) { return () => h('div', p.title) } },
  StatusTag: { props: ['status'], setup(p: any) { return () => h('span', p.status) } },
  formatTaskTitle: (r: any) => r?.title ?? '',
}))
vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  workbenchService: {
    listMyTodos: vi.fn(async () => { H.facadeCalls.push('listMyTodos'); return { data: { data: [], count: 0 } } }),
    unreadCount: vi.fn(async () => { H.facadeCalls.push('unreadCount'); return { data: { count: 0 } } }),
    listRecentMessages: vi.fn(async () => { H.facadeCalls.push('listRecentMessages'); return { data: { data: [] } } }),
    noticeUnreadCount: vi.fn(async () => { H.facadeCalls.push('noticeUnreadCount'); return { data: { count: 0 } } }),
    listNotice: vi.fn(async () => { H.facadeCalls.push('listNotice'); return { data: [], count: 0 } }),
  },
  contentCenterService: { listForReview: vi.fn(async () => ({ data: { data: [] } })) },
  approvalTaskService: {
    listTodo: vi.fn(async () => { H.facadeCalls.push('listTodo'); return { data: { data: [] } } }),
    listStarted: vi.fn(async () => ({ data: { count: 0 } })),
  },
}))

async function mountView(comp: any) {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(comp)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) },
  })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function byTestId(host: HTMLElement, id: string): HTMLElement | null {
  return host.querySelector(`[data-testid="${id}"]`) as HTMLElement | null
}

beforeEach(() => {
  H.roles = ['admin']
  H.facadeCalls.length = 0
  H.apiCalls.length = 0
})

describe('R4 P1-01 今日概览：一屏回答「我今天要做什么」', () => {
  it('WorkbenchToday 真渲染出专属视图与 h1（一屏一职责）', async () => {
    const { default: View } = await import('./WorkbenchToday.vue')
    const { host, app } = await mountView(View)
    expect(byTestId(host, 'workbench-today-view'), '领域专属视图根').not.toBeNull()
    expect(byTestId(host, 'workbench-today-h1'), '一屏一个主标题').not.toBeNull()
    expect(host.querySelector('h1')?.textContent ?? '').toContain('今日概览')
    app.unmount(); host.remove()
  })

  it('四角色按 roles 裁剪出不同卡片集合（不堆叠所有卡片）', async () => {
    const { default: View } = await import('./WorkbenchToday.vue')
    const cardKeys = (host: HTMLElement) =>
      Array.from(host.querySelectorAll('[data-testid^="today-card-"]')).map((e) => e.getAttribute('data-testid')!.replace('today-card-', ''))

    H.roles = ['admin']
    const admin = await mountView(View)
    expect(cardKeys(admin.host)).toEqual(['todo', 'unread', 'notice', 'pendingContent'])
    expect(admin.host.textContent ?? '').toContain('管理员')
    admin.app.unmount(); admin.host.remove()

    H.roles = ['employee']
    const staff = await mountView(View)
    expect(cardKeys(staff.host)).toEqual(['todo', 'unread', 'started', 'notice'])
    expect(staff.host.textContent ?? '').toContain('员工')
    staff.app.unmount(); staff.host.remove()

    H.roles = ['manager']
    const mgr = await mountView(View)
    expect(cardKeys(mgr.host)).toEqual(['todo', 'unread', 'notice'])
    mgr.app.unmount(); mgr.host.remove()

    H.roles = ['it_admin']
    const it = await mountView(View)
    expect(cardKeys(it.host)).toEqual(['todo', 'unread', 'notice'])
    it.app.unmount(); it.host.remove()
  })

  it('渲染出的卡片都有真实数据源：数据到位后不出现恒为 — 的空壳卡', async () => {
    const { default: View } = await import('./WorkbenchToday.vue')
    const cardValues = (host: HTMLElement) =>
      Array.from(host.querySelectorAll('.today-card-value')).map((e) => (e.textContent ?? '').trim())
    for (const roles of [['admin'], ['employee'], ['manager'], ['it_admin']]) {
      H.roles = roles
      const { host, app } = await mountView(View)
      expect(cardValues(host), roles.join(',') + ' 存在恒为 — 的空壳卡').not.toContain('—')
      app.unmount(); host.remove()
    }
  })

  it('P1-01 数据走 workbenchService 门面，不直连字面端点', async () => {
    const { default: View } = await import('./WorkbenchToday.vue')
    const { host, app } = await mountView(View)
    expect(H.facadeCalls).toContain('listMyTodos')
    expect(H.facadeCalls).toContain('noticeUnreadCount')
    expect(H.facadeCalls).toContain('listNotice')
    expect(H.apiCalls.join(' '), '不得直连 /message/unread/count').not.toContain('/message/unread/count')
    app.unmount(); host.remove()
  })
})

describe('R4 P2-01 待我审批：只做列表+批量+筛选', () => {
  it('ApprovalTodo 真渲染出筛选/列表/详情链接与门面调用', async () => {
    const { default: View } = await import('./ApprovalTodo.vue')
    const { host, app } = await mountView(View)
    expect(byTestId(host, 'approval-todo-view')).not.toBeNull()
    expect(host.querySelector('input[type="search"]'), '按标题筛选输入框').not.toBeNull()
    expect(host.querySelector('input[type="checkbox"]')?.getAttribute('aria-label') ?? '', '旧批量锚点').toContain('批量')
    expect(host.querySelector('button[type="submit"]')?.textContent ?? '', '搜索按钮').toContain('搜索')
    expect(H.facadeCalls).toContain('listTodo')
    app.unmount(); host.remove()
  })

  it('待办项点开进详情 /approval/detail/，且不承担表单与流转', async () => {
    const { default: View } = await import('./ApprovalTodo.vue')
    // 注入一条待办，验证详情链接真的带 /approval/detail/ 前缀
    const { approvalTaskService } = await import('../../../../packages/apis/src/domainFacades')
    ;(approvalTaskService.listTodo as any).mockResolvedValueOnce({ data: { data: [{ id: 'T-1', title: '待办甲', taskStatus: 'TODO' }] } })
    const { host, app } = await mountView(View)
    // 待办项内所有链接都必须指向详情（标题 + 办理按钮两处），任一被篡改即红。
    const links = Array.from(host.querySelectorAll('[data-testid="approval-todo-list"] a'))
    expect(links.length, '待办项内应有详情链接').toBeGreaterThan(0)
    for (const a of links) expect(a.getAttribute('href') ?? '', '点开进详情').toMatch(/^\/approval\/detail\//)
    expect(host.querySelector('[class*="modal-overlay"]'), '本页不允许表单 modal').toBeNull()
    expect(Array.from(host.querySelectorAll('button')).some((b) => /^(approve|reject)$/i.test(b.textContent?.trim() ?? '')), '本页不提交审批流转').toBe(false)
    app.unmount(); host.remove()
  })
})

// main.ts 是路由装配入口（import 即启动 app、routes 内联未 export），下列配置断言无法行为化，
// 保留源码文本断言但用容忍空白/引号的正则（t812/t814/t820/t832 既定做法）。
const MAIN_TS = readFileSync(resolve(import.meta.dirname, '../main.ts'), 'utf8')
const asRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const routeLiteral = (p: string) => new RegExp(`['"]\\s*${asRe(p)}\\s*['"]`)

describe('R4 路由切换与保护性零回归', () => {
  it('两条目标 IA 路由 component 指向领域新视图', () => {
    expect(MAIN_TS).toMatch(new RegExp(`path\\s*:\\s*['"]/workbench/today['"][\\s\\S]{0,200}?component\\s*:\\s*[^\\n]*WorkbenchToday`))
    expect(MAIN_TS).toMatch(new RegExp(`path\\s*:\\s*['"]/approval/todo['"][\\s\\S]{0,200}?component\\s*:\\s*[^\\n]*ApprovalTodo`))
  })

  it('旧 URL 作废：仅 AppShellHome 与 login 兜底两处 redirect，目标 IA 路径全集保留', () => {
    const redirects = [...MAIN_TS.matchAll(/redirect\s*:\s*['"]([^'"]+)['"]/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toMatch(/\{\s*path\s*:\s*['"]\/:pathMatch\(\.\*\)\*\/?['"]\s*,\s*redirect\s*:\s*['"]\/login['"]\s*\}/)
    for (const p of ['/workbench/today', '/approval/todo']) expect(MAIN_TS, p).toMatch(routeLiteral(p))
  })
})
