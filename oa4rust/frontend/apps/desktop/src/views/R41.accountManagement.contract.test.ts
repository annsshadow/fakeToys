// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R41b 修复 R41-F1：账号管理必须走真实 GET /users/list，运行时 mock 验证真渲染。
 * t143 旧实现 searchPeople({}) 空 body 恒空，此契约第⑦项可抓功能空洞（换回空body必红）。
 * t675：延续 note 085 判据——能行为化的改挂载后断言 DOM（②③⑥），
 * 不能行为化的（路由表/`v-for :key`/风格守卫）保留源码断言并写明理由（①④⑤）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, defineComponent, h, nextTick, ref, type Ref } from 'vue'

// t675：③ 要断言 loading→error→empty→normal 四态，需要一个可手动拨动的 query 返回。
// 非手动模式下保持旧 mock 的「挂载后自动解析 queryFn」行为，⑦ 照旧走真实渲染。
interface ManualQuery {
  data: Ref<unknown>
  error: Ref<unknown>
  isLoading: Ref<boolean>
  refetch: ReturnType<typeof vi.fn>
}
let manualAccounts: ManualQuery | null = null
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    if (manualAccounts && opts.queryKey?.[2] === 'accounts') return manualAccounts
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

const B_OPEN = '<section class="o2-card am-accounts" role="region" aria-label="账号列表">'
const C_OPEN = '<section class="o2-card am-back" role="region" aria-label="返回通讯录">'
function between(start: string, end: string): string {
  const a = src.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = src.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return src.slice(a, b + end.length)
}

// R41b 运行时 mock：GET /person/list/-/next/100 返回 auth_person 真实字段形状（含服务端 locked）。
// usersResponse 为可变开关，用于同一测试内切换真实数据/空数据两态。
const REAL_USERS = [
  { id: 'u-1', uniqueId: 'zhangsan', name: '张三', mobile: '13800000001', email: 'zhang@example.test', locked: false },
  { id: 'u-2', uniqueId: 'lisi', name: '李四', mobile: '13800000002', email: 'li@example.test', locked: true },
]
let usersResponse: unknown[] = REAL_USERS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => { calls.push({ verb: 'get', path }); if (path === '/person/list/-/next/100') return { data: usersResponse }; return { data: [] } }),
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
  // 桌面端真实路由由 main.ts 提供；行为用例只关心视图输出，用最小 router-link 替代。
  app.component('router-link', defineComponent({
    props: { to: { type: String, required: true } },
    setup(props, { slots }) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  }))
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }

describe('R41b 账号管理：真端点真渲染 + 原三分区契约', () => {
  beforeEach(() => { calls.length = 0; usersResponse = REAL_USERS; manualAccounts = null })
  afterEach(() => { manualAccounts = null })

  // 保留源码断言的理由：main.ts 是应用引导，没有导出路由表；要行为化就得执行整个 createApp 引导，
  // 超出视图契约的范围。这里断言的正是「路由注册文本」这个唯一可检查的载体。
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

  // 行为断言（原：源码锚点 between() + 顶层 opening 行号相邻）。
  it('②三分区 role=region 真渲染：数量 3、DOM 顺序 概览→列表→返回、内容各归其位', async () => {
    const { host, app } = await mountAccounts()
    await flush()
    const regions = [...host.querySelectorAll<HTMLElement>('[role="region"]')]
    expect(regions.map((r) => r.getAttribute('aria-label'))).toEqual(['账号概览', '账号列表', '返回通讯录'])
    const parent = regions[0].parentElement
    expect(regions.every((r) => r.parentElement === parent), '三分区必须是同一父级的顶层兄弟').toBe(true)
    expect([...(parent?.children ?? [])].filter((c) => c.getAttribute('role') === 'region'), '顶层只应有这三个 region').toHaveLength(3)
    expect(regions[0].textContent).toContain('账号概览')
    expect(regions[1].textContent).toContain('账号列表')
    expect(regions[2].textContent).toContain('返回通讯录')
    app.unmount(); host.remove()
  })

  // 行为断言（原：模板源码里 AsyncState/EmptyState/ul 的 opening 行严格相邻）。
  it('③账号列表四态：loading→error（可重试）→empty→normal', async () => {
    const data = ref<unknown>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const refetch = vi.fn()
    manualAccounts = { data, error, isLoading, refetch }
    const { host, app } = await mountAccounts()
    await flush()
    expect(host.querySelector('[role="status"]')?.textContent, 'loading 态未渲染').toContain('加载中')

    isLoading.value = false
    error.value = new Error('服务端 500')
    await flush()
    // 概览区块本身也有 role=alert 的数据源说明，所以按「带重试按钮的 alert」定位异步错误态。
    const errorBox = [...host.querySelectorAll('[role="alert"]')].find((el) => el.querySelector('button'))
    expect(errorBox?.textContent, 'error 态未展示服务端文案').toContain('服务端 500')
    const retry = [...host.querySelectorAll('button')].find((b) => b.textContent === '重试')
    expect(retry, 'error 态缺重试按钮').toBeDefined()
    retry?.click()
    await flush()
    expect(refetch, '重试未触发 query.refetch').toHaveBeenCalledTimes(1)

    error.value = null
    data.value = { rows: [], total: 0 }
    await flush()
    expect(host.textContent, 'empty 态未渲染').toContain('暂无账号数据')

    data.value = { rows: REAL_USERS, total: 2 }
    await flush()
    const rows = host.querySelectorAll('[data-testid="am-list"] li')
    expect(rows, 'normal 态未渲染真实行').toHaveLength(2)
    app.unmount(); host.remove()
  })

  // 保留源码断言的理由（逐条）：
  // - 位置拆分守卫（.split/.parts[/[0]/[1]）：字段齐全时位置解析也渲染正确，行为断言区分不了，
  //   这是健壮性/风格守卫。
  // - 直连 api.get/api.post 守卫：架构约束「必须经门面」，等价直连行为上无法区分。
  // - 门面其它方法存在性 + 顶层 Object.assign 计数：不在本视图行为面内。
  // 已删除（被行为断言覆盖）：row.name/mobile/email/locked（⑦ 渲染真字段）、
  // listLoginAccounts() 与端点串（⑦ 断言真实 GET 路径）、searchPeople({})（⑦ 断言无 POST）。
  it('④风格/架构守卫：禁位置拆分、禁直连 sdk、门面其它方法不被删', () => {
    for (const bad of ['.split(', '.parts[', '[0]', '[1]']) expect(src, '出现位置拆分 ' + bad).not.toContain(bad)
    expect(src).not.toContain('api.get(')
    expect(src).not.toContain('api.post(')
    const aStart = facade.indexOf('export const orgPersonService')
    const aEnd = facade.indexOf('\n}', aStart)
    const aBlock = facade.slice(aStart, aEnd)
    for (const m of ['getDepartmentTree', 'searchPeople', 'getPersonDetail']) expect(aBlock, '既有方法 ' + m + ' 被改').toContain(m + ':')
    expect([...facade.matchAll(/Object\.assign\(apis,/g)].length, '顶层 Object.assign 计数被改').toBe(1)
  })

  // 保留源码断言的理由：v-for 的 :key 是渲染器内部状态，DOM 上不可观测；
  // accountKey 的取值优先级是纯实现细节（同名不同 id 在 DOM 上也看不出差异）。
  it('⑤id 域一致：列表 :key=accountKey(row) 且优先真实 id', () => {
    const list = between(B_OPEN, C_OPEN)
    expect(list).toContain(':key="accountKey(row)"')
    expect(src).toContain('function accountKey(row: Row): string')
    expect(src).toContain('String(row.id ?? row.uniqueId ?? row.name ??')
  })

  // 行为断言（原：源码含 '—'/'数据源'/role=alert/NoticeBar/EmptyState/@click/to=）
  it('⑥诚实占位、真链接与语义角色，无死控件', async () => {
    const { host, app } = await mountAccounts()
    await flush()
    expect(host.querySelector('[data-testid="account-management-view"]')).not.toBeNull()
    expect(host.textContent).toContain('数据源')
    const back = [...host.querySelectorAll('a')].find((a) => a.getAttribute('href') === '/org/directory')
    expect(back?.textContent, '返回通讯录链接缺失或目标被改').toContain('返回通讯录')
    expect(host.querySelector('a[href="#"]'), '出现死链接 href="#"').toBeNull()
    expect(host.querySelectorAll('[role="alert"]').length, '概览数据源说明用 role=alert').toBeGreaterThan(0)
    expect(host.querySelectorAll('[role="note"]').length, '说明/分页提示用 role=note').toBeGreaterThan(0)
    const reload = [...host.querySelectorAll('button')].find((b) => b.textContent === '重新加载')
    expect(reload, '缺「重新加载」真控件').toBeDefined()
    app.unmount(); host.remove()
  })

  // 行为断言：缺失字段显示 '—' 而不是空白（原：源码 toContain('—') 无法区分占位与文案）。
  it('⑥b 缺失字段以 — 占位（手机/邮箱/部门）', async () => {
    usersResponse = [{ id: 'u-9', name: '王五' }]
    const { host, app } = await mountAccounts()
    await flush()
    const row = host.querySelector('[data-testid="am-list"] li')
    expect(row?.textContent).toContain('手机—')
    expect(row?.textContent).toContain('邮箱—')
    expect(row?.textContent).toContain('部门—')
    app.unmount(); host.remove()
  })

  it('⑦运行时真渲染：GET /users/list 真被调用且真实字段进 DOM，空数据才空态（R41-F1）', async () => {
    usersResponse = REAL_USERS
    const { host, app } = await mountAccounts()
    await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === '/person/list/-/next/100'), '未调 GET /person/list/-/next/100').toBe(true)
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
