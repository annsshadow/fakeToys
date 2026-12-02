// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R45 我的团队：/app/org/team 从部门树错配修正为团队成员+出勤摘要真视图。
 * 蓝图 P3-03；成员走真实 GET /api/users/list（listUsers 门面），出勤摘要无专门数据源按 R16c 诚实降级。
 * 第⑦项运行时真渲染活断言可抓功能空洞（成员恒返回空但仍调门面必红）。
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

const V = resolve(import.meta.dirname, './MyTeamView.vue')
const M = resolve(import.meta.dirname, '../main.ts')
const R33 = resolve(import.meta.dirname, './R33.orgChart.contract.test.ts')
const F = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const src = readFileSync(V, 'utf8')
const main = readFileSync(M, 'utf8')
const r33 = readFileSync(R33, 'utf8')
const facade = readFileSync(F, 'utf8')

const A_OPEN = '<section class="glass-card mt-overview" role="region" aria-label="团队概览">'
const B_OPEN = '<section class="glass-card mt-members" role="region" aria-label="成员列表">'
const C_OPEN = '<section class="glass-card mt-attendance" role="region" aria-label="出勤异常摘要">'
function between(start: string, end: string): string {
  const a = src.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = src.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return src.slice(a, b + end.length)
}

const REAL_MEMBERS = [
  { id: 'u-1', name: '张三', mobile: '13800000001', email: 'zhang@example.test', unitId: 'd-1' },
  { id: 'u-2', name: '李四', mobile: '13800000002', email: 'li@example.test', unitId: 'd-2' },
]
let membersResponse: unknown[] = REAL_MEMBERS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => { calls.push({ verb: 'get', path }); if (path === '/api/users/list') return { data: membersResponse }; return { data: [] } }),
    post: vi.fn(async (path: string) => { calls.push({ verb: 'post', path }); return { data: null } }),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

async function mountTeam() {
  const { default: View } = await import('./MyTeamView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }

describe('R45 我的团队：语义修正 + 真成员数据 + 诚实出勤降级', () => {
  beforeEach(() => { calls.length = 0; membersResponse = REAL_MEMBERS })

  it('①main.ts /app/org/team 改 MyTeamView 真 component 非 redirect，其余路由零改', () => {
    const i = main.indexOf("path: '/app/org/team'")
    expect(i).toBeGreaterThanOrEqual(0)
    const block = main.slice(i, main.indexOf('        },', i))
    expect(block).toContain("name: 'MyTeamView'")
    expect(block).toContain("component: () => import('./views/MyTeamView.vue')")
    expect(block).toContain("title: '我的团队'")
    expect(block).not.toContain('redirect:')
    expect(block).not.toContain('OrgChartView')
    const aliases = [...main.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 条 admin 别名一字不动').toBe(58)
    expect(main).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(main).toContain("name: 'SystemOperationsView'")
    expect(main).toContain("name: 'StudioHub'")
    expect(main).toContain("path: '/app/org/directory'")
    expect(main).toContain("path: '/app/org/person/:id'")
    expect(main).toContain("path: 'attendance'")
    expect(main).toContain("name: 'AttendanceApp'")
  })

  it('②三分区 role=region 顶层 openings 严格相邻 b=a+1/c=b+1 + 锚点切片', () => {
    expect(src.match(/role="region"/g)?.length ?? 0).toBe(3)
    const openings = src.split('\n').filter((l) => /^ {4}<(section|div|header)\b/.test(l))
    const a = openings.findIndex((l) => l.includes('aria-label="团队概览"'))
    const b = openings.findIndex((l) => l.includes('aria-label="成员列表"'))
    const c = openings.findIndex((l) => l.includes('aria-label="出勤异常摘要"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBe(a + 1)
    expect(c).toBe(b + 1)
    expect(between(A_OPEN, B_OPEN)).toContain('团队概览')
    expect(between(B_OPEN, C_OPEN)).toContain('成员列表')
    expect(between(C_OPEN, '</section>')).toContain('出勤异常摘要')
  })

  it('③成员列表四态链 loading→error→empty→normal 严格相邻', () => {
    const listSlice = between(B_OPEN, C_OPEN)
    const opens = listSlice.split('\n').filter((l) => /^ {6}<(p|div|ul)\b/.test(l))
    const i = opens.findIndex((l) => l.includes('membersQuery.isLoading.value'))
    expect(i, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'error 未紧随 loading').toContain('membersLoadError')
    expect(opens[i + 2], 'empty 未紧随 error').toContain('members.length === 0')
    expect(opens[i + 3], 'normal 未紧随 empty').toContain('mt-list')
  })

  it('④字段按真实列按名取值禁位置拆分；id 域一致；门面复用 listUsers() 真端点', () => {
    const list = between(B_OPEN, C_OPEN)
    for (const f of ['row.name', 'row.mobile', 'row.email', 'row.unitId']) expect(list, '缺真实字段 ' + f).toContain(f)
    expect(list).toContain(':key="memberKey(row)"')
    expect(src).toContain('function memberKey(row: Row): string')
    expect(src).toContain('String(row.id ?? row.unique ?? row.name ??')
    for (const bad of ['.split(', '.parts[', '[0]', '[1]']) expect(src).not.toContain(bad)
    expect(src).toContain('orgPersonService.listUsers()')
    expect(src).not.toContain('getMyTeam')
    expect(src).not.toContain('api.get(')
    expect(src).not.toContain('api.post(')
    const aStart = facade.indexOf('export const orgPersonService')
    const aEnd = facade.indexOf('\n}', aStart)
    const aBlock = facade.slice(aStart, aEnd)
    expect(aBlock, 'listUsers 缺失').toMatch(/listUsers:\s*\(\)\s*=>\s*api\.get\('\/api\/users\/list'\)/)
    expect([...facade.matchAll(/Object\.assign\(apis,/g)].length, '顶层 Object.assign 计数被改').toBe(1)
  })

  it('⑤真消费无死控件：人→人员详情真路由；出勤摘要诚实降级；守卫锚点', () => {
    const members = between(B_OPEN, C_OPEN)
    const attendance = between(C_OPEN, '</section>')
    expect(members, '人未链人员详情').toContain("'/app/org/person/'")
    expect(members, '不是 router-link').toContain('<router-link')
    expect(attendance, '出勤摘要应说明数据源限制').toContain('数据源')
    expect(attendance, '出勤摘要诚实降级').toMatch(/暂不可用|暂无/)
    expect(src, '缺重试').toContain('@click="reloadMembers"')
    expect(src).toContain('role="alert"')
    expect(src).toContain('role="status"')
    expect(src).toContain('—')
    expect(src).toContain('data-testid="my-team-view"')
    expect(src).not.toContain('href="#"')
    expect(src).not.toContain('noop')
  })

  it('⑥R33 契约同步：team 路由活断言改指 MyTeamView，OrgChartView 保留职责不删', () => {
    expect(r33, 'R33 仍写死 team→OrgChartView 路由').not.toContain("name: 'OrgChartView'," )
    expect(r33, 'R33 未同步新路由').toContain("name: 'MyTeamView'")
    expect(r33, 'R33 部门树文件断言被删').toContain('OrgChartView.vue')
    expect(r33, 'R33 部门树职责断言被删').toContain('getDepartmentTree')
    expect(r33, 'R33 58别名基线被软化').toContain('58')
  })

  it('⑦运行时真渲染：GET /api/users/list 真调用且真实字段进 DOM，空数据才空态（R41-F1/R43-F1 防线）', async () => {
    membersResponse = REAL_MEMBERS
    const { host, app } = await mountTeam()
    await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === '/api/users/list'), '未调 GET /api/users/list').toBe(true)
    expect(calls.some((c) => c.verb === 'post'), '禁 POST 空 body').toBe(false)
    const text = host.textContent ?? ''
    for (const value of REAL_MEMBERS.flatMap((u) => [u.name, u.mobile, u.email, u.unitId])) {
      expect(text, '真实字段 ' + value + ' 未渲染进 DOM').toContain(value)
    }
    app.unmount(); host.remove()
    calls.length = 0
    membersResponse = []
    const { host: host2, app: app2 } = await mountTeam()
    await flush()
    expect(host2.textContent ?? '', '空数据才应显示空态').toContain('暂无团队成员')
    app2.unmount(); host2.remove()
  })
})
