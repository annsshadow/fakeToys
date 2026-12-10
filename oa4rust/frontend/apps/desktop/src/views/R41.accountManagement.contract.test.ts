// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R41b 修复 R41-F1：账号管理必须走真实 GET /users/list，运行时 mock 验证真渲染。
 * t143 旧实现 searchPeople({}) 空 body 恒空，此契约第⑦项可抓功能空洞（换回空body必红）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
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

const V = resolve(import.meta.dirname, './AccountManagementView.vue')
const M = resolve(import.meta.dirname, '../main.ts')
const F = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const src = readFileSync(V, 'utf8')
const main = readFileSync(M, 'utf8')
const facade = readFileSync(F, 'utf8')

const A_OPEN = '<section class="o2-card am-overview" role="region" aria-label="账号概览">'
const B_OPEN = '<section class="o2-card am-accounts" role="region" aria-label="账号列表">'
const C_OPEN = '<section class="o2-card am-back" role="region" aria-label="返回通讯录">'
function between(start: string, end: string): string {
  const a = src.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = src.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return src.slice(a, b + end.length)
}

// R41b 运行时 mock：GET /person/list/id/next/100 返回 auth_person 真实字段形状（含服务端 locked）。
// usersResponse 为可变开关，用于同一测试内切换真实数据/空数据两态。
const REAL_USERS = [
  { id: 'u-1', uniqueId: 'zhangsan', name: '张三', mobile: '13800000001', email: 'zhang@example.test', locked: false },
  { id: 'u-2', uniqueId: 'lisi', name: '李四', mobile: '13800000002', email: 'li@example.test', locked: true },
]
let usersResponse: unknown[] = REAL_USERS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => { calls.push({ verb: 'get', path }); if (path === '/person/list/id/next/100') return { data: usersResponse }; return { data: [] } }),
    post: vi.fn(async (path: string) => { calls.push({ verb: 'post', path }); return { data: null } }),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

async function mountAccounts() {
  const { default: View } = await import('./AccountManagementView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }

describe('R41b 账号管理：真端点真渲染 + 原三分区契约', () => {
  beforeEach(() => { calls.length = 0; usersResponse = REAL_USERS })

  it('①main.ts /org/accounts 真 component 非 redirect，其余路由零改', () => {
    const i = main.indexOf("path: '/org/accounts'")
    expect(i).toBeGreaterThanOrEqual(0)
    const block = main.slice(i, main.indexOf('        },', i))
    expect(block).toContain("name: 'AccountManagementView'")
    expect(block).toContain("component: () => import('./views/AccountManagementView.vue')")
    expect(block).toContain("title: '账号管理'")
    expect(block).not.toContain('redirect:')
    const redirects = [...main.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(main).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(main, '裁撤页 SystemOperationsView 残留').not.toContain("name: 'SystemOperationsView'")
    expect(main, '裁撤页 StudioHub 残留').not.toContain("name: 'StudioHub'")
    expect(main).toContain("path: '/org/directory'")
  })

  it('②三分区 role=region 顶层 openings 严格相邻 b=a+1/c=b+1', () => {
    expect(src.match(/role="region"/g)?.length ?? 0).toBe(3)
    const openings = src.split('\n').filter((l) => /^ {4}<(section|div|header)\b/.test(l))
    const a = openings.findIndex((l) => l.includes('aria-label="账号概览"'))
    const b = openings.findIndex((l) => l.includes('aria-label="账号列表"'))
    const c = openings.findIndex((l) => l.includes('aria-label="返回通讯录"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBe(a + 1)
    expect(c).toBe(b + 1)
    expect(between(A_OPEN, B_OPEN)).toContain('账号概览')
    expect(between(B_OPEN, C_OPEN)).toContain('账号列表')
  })

  it('③账号列表四态链 loading→error→empty→normal 严格相邻', () => {
    const listSlice = between(B_OPEN, C_OPEN)
    const opens = listSlice.split('\n').filter((l) => /^\s*<(AsyncState|EmptyState|ul)\b/.test(l))
    const i = opens.findIndex((l) => l.includes('<AsyncState'))
    expect(i, '缺 AsyncState 统一异步态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'empty 未紧随异步态').toContain('accounts.length === 0')
    expect(opens[i + 2], 'normal 未紧随 empty').toContain('am-list')
    expect(listSlice, 'AsyncState 必须消费 loading/error/retry').toMatch(/<AsyncState[^>]*accountsQuery\.isLoading\.value[^>]*accountsLoadError[^>]*@retry="reloadAccounts"/s)
  })

  it('④字段按真实列按名取值禁位置拆分；门面复用+真端点', () => {
    const list = between(B_OPEN, C_OPEN)
    for (const f of ['row.name', 'row.mobile', 'row.email', 'row.locked']) expect(list, '缺真实字段 ' + f).toContain(f)
    expect(list).toContain('accountKey(row)')
    for (const bad of ['.split(', '.parts[', '[0]', '[1]']) expect(src).not.toContain(bad)
    expect(src).toContain('orgPersonService.listLoginAccounts()')
    expect(src).not.toContain('searchPeople({})')
    expect(src).not.toContain('api.get(')
    expect(src).not.toContain('api.post(')
    const aStart = facade.indexOf('export const orgPersonService')
    const aEnd = facade.indexOf('\n}', aStart)
    const aBlock = facade.slice(aStart, aEnd)
    expect(aBlock, 'listLoginAccounts 缺失').toMatch(/listLoginAccounts:\s*\(\)\s*=>/)
    expect(aBlock, 'listLoginAccounts 端点/动词被改').toMatch(/api\.get\('\/person\/list\/id\/next\/100'\)/)
    for (const m of ['getDepartmentTree', 'searchPeople', 'getPersonDetail']) expect(aBlock, '既有方法 ' + m + ' 被改').toContain(m + ':')
    expect([...facade.matchAll(/Object\.assign\(apis,/g)].length, '顶层 Object.assign 计数被改').toBe(1)
  })

  it('⑤id 域一致：列表 :key=accountKey(row) 且优先真实 id', () => {
    const list = between(B_OPEN, C_OPEN)
    expect(list).toContain(':key="accountKey(row)"')
    expect(src).toContain('function accountKey(row: Row): string')
    expect(src).toContain('String(row.id ?? row.uniqueId ?? row.name ??')
  })

  it('⑥诚实占位与真链接，真消费无死控件', () => {
    expect(src).toContain('—')
    expect(src).toContain('数据源')
    // 异步错误由 AsyncState 的 role="alert" 提供；空态/说明由 EmptyState/NoticeBar 的 role="note" 提供。
    expect(src, '统一异步组件须消费 AsyncState 错误态').toContain('<AsyncState')
    expect(src).toContain('role="alert"')
    // role=note 由共享组件提供；视图须消费 NoticeBar/EmptyState 而非内联写死。
    expect(src, '说明须用 NoticeBar（内含 role=note）').toContain('<NoticeBar')
    expect(src, '空态须用 EmptyState（内含 role=note）').toContain('<EmptyState')
    expect(src).toContain('@click="reloadAccounts"')
    expect(src).toContain('to="/org/directory"')
    expect(src).toContain('data-testid="account-management-view"')
    expect(src).not.toContain('href="#"')
  })

  it('⑦运行时真渲染：GET /users/list 真被调用且真实字段进 DOM，空数据才空态（R41-F1）', async () => {
    usersResponse = REAL_USERS
    const { host, app } = await mountAccounts()
    await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === '/person/list/id/next/100'), '未调 GET /person/list/id/next/100').toBe(true)
    expect(calls.some((c) => c.verb === 'post'), 'R41-F1 空 body POST 未清零').toBe(false)
    const text = host.textContent ?? ''
    for (const value of REAL_USERS.flatMap((u) => [u.name, u.mobile, u.email, u.locked ? '已锁定' : '启用'])) {
      expect(text, '真实字段 ' + value + ' 未渲染进 DOM').toContain(value)
    }
    app.unmount(); host.remove()
    calls.length = 0
    usersResponse = []
    const { host: host2, app: app2 } = await mountAccounts()
    await flush()
    expect(host2.textContent ?? '', '空数据才应显示空态').toContain('暂无账号数据')
    app2.unmount(); host2.remove()
  })
})
