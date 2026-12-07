// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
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

const V = resolve(import.meta.dirname, './AdminProgramsView.vue')
const M = resolve(import.meta.dirname, '../main.ts')
const F = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const src = readFileSync(V, 'utf8')
const main = readFileSync(M, 'utf8')
const facade = readFileSync(F, 'utf8')

const A_OPEN = '<section class="glass-card apm-overview" role="region" aria-label="程序概览">'
const B_OPEN = '<section class="glass-card apm-list" role="region" aria-label="程序列表">'
const C_OPEN = '<section class="glass-card apm-actions" role="region" aria-label="受控操作区">'
function between(start: string, end: string): string {
  const a = src.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = src.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return src.slice(a, b + end.length)
}

// R43b 运行时 mock：GET /api/program_center/application/list 返回程序中心真实列形状。
// appsResponse 为可变开关，用于同一测试内切换真实数据/空数据两态。
const REAL_APPS = [
  { id: 'p-1', name: '报销程序', createTime: '2026-11-20 10:00' },
  { id: 'p-2', name: '审批程序', createTime: '2026-11-21 11:30' },
]
let appsResponse: unknown[] = REAL_APPS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => { calls.push({ verb: 'get', path }); if (path === '/api/program_center/application/list') return { data: appsResponse }; return { data: [] } }),
    post: vi.fn(async (path: string) => { calls.push({ verb: 'post', path }); return { data: null } }),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

async function mountPrograms() {
  const { default: View } = await import('./AdminProgramsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }

describe('R43 程序与部署 AdminProgramsView 三分区 IA 契约', () => {
  beforeEach(() => { calls.length = 0; appsResponse = REAL_APPS })
  it('①main.ts /app/admin/programs 真 component 非 redirect，其余路由零改', () => {
    const i = main.indexOf("path: '/app/admin/programs'")
    expect(i).toBeGreaterThanOrEqual(0)
    const block = main.slice(i, main.indexOf('        },', i))
    expect(block).toContain("name: 'AdminProgramsView'")
    expect(block).toContain("component: () => import('./views/AdminProgramsView.vue')")
    expect(block).toContain("title: '程序与部署'")
    expect(block).not.toContain('redirect:')
    // 58 admin 别名、login 兜底、控制入口、R39/R37 真路由零改
    const aliases = [...main.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 条 admin 别名一字不动').toBe(58)
    expect(main).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(main).toContain("{ path: '', redirect: '/app/admin/control-panel' }")
    expect(main).toContain("name: 'SystemOperationsView'")
    expect(main).toContain("name: 'StudioHub'")
    // 本轮不动的三条 redirect
    expect(main).toContain("path: '/app/admin/settings'")
    expect(main).toContain("path: '/app/admin/logs'")
    expect(main).toContain("path: '/app/admin/notifications'")
    // R3-A：旧 /app/admin/logs 一层 redirect 到日志单入口仍保留（旧 URL 兼容）
    expect(main).toContain("redirect: '/app/admin/log-viewer'")
  })

  it('②三分区 role=region 顶层 openings 严格相邻 b=a+1/c=b+1', () => {
    expect(src.match(/role="region"/g)?.length ?? 0).toBe(3)
    const openings = src.split('\n').filter((l) => /^ {4}<(section|div|header)\b/.test(l))
    const a = openings.findIndex((l) => l.includes('aria-label="程序概览"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(openings[a + 1], 'B 未紧随 A').toContain('aria-label="程序列表"')
    expect(openings[a + 2], 'C 未紧随 B').toContain('aria-label="受控操作区"')
    expect(between(A_OPEN, B_OPEN)).toContain('程序概览')
    expect(between(B_OPEN, C_OPEN)).toContain('程序列表')
    expect(between(C_OPEN, '</template>')).toContain('受控操作')
  })

  it('③程序列表四态链 loading→error→empty→normal 严格相邻', () => {
    const slice = between(B_OPEN, C_OPEN)
    const opens = slice.split('\n').filter((l) => /^ {6}<(p|div|ul)\b/.test(l))
    const i = opens.findIndex((l) => l.includes('appsQuery.isLoading.value'))
    expect(i, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'error 未紧随 loading').toContain('appsLoadError')
    expect(opens[i + 2], 'empty 未紧随 error').toContain('applications.length === 0')
    expect(opens[i + 3], 'normal 未紧随 empty').toContain('apm-list-ul')
  })

  it('④字段按名无位置拆分，id 域一致，门面端点命中且真调用', () => {
    const rows = between(B_OPEN, C_OPEN)
    expect(rows).toContain('app.name')
    expect(rows).toContain('app.createTime')
    expect(rows).toContain('创建时间')
    expect(rows).not.toContain('deployTime')
    expect(rows).toContain(':key="applicationKey(app)"')
    expect(src).toContain('function applicationKey')
    expect(src).toContain('String(row.id ?? row.name ?? row.appName ??')
    for (const bad of ['.split(', '.parts[', '[0]', '[1]']) {
      expect(src, '禁位置拆分 ' + bad).not.toContain(bad)
    }
    expect(src).toContain('systemAdminService.listApplications()')
    expect(facade).toContain("api.get('/api/program_center/application/list')")
    expect(facade).toContain('systemAdminService')
    expect(facade).toContain('Object.assign(apis, {')
    expect(src).not.toContain('api.get(')
    expect(src).not.toContain('api.post(')
  })

  it('⑤真消费无死控件，受控操作诚实降级，真链接', () => {
    expect(src).toContain('@click="reloadApplications"')
    // 操作区无真实写端点：禁用态 + 真链到已注册程序中心，不伪造按钮
    const actions = between(C_OPEN, '</template>')
    expect(actions).toContain('disabled')
    expect(actions).toContain('只读')
    expect(actions).toContain('to="/app/admin/program"')
    expect(main).toContain("path: 'program'")
    expect(main).toContain("name: 'ProgramCenterApp'")
    expect(main).toContain("path: 'log-viewer'")
    expect(src).toContain('to="/app/admin/log-viewer"')
    expect(src).not.toContain('href="#"')
    expect(src).not.toContain('@click="noop"')
    expect(src).toContain('role="alert"')
    expect(src).toContain('role="status"')
    expect(src).toContain('—')
    expect(src).toContain('数据源')
    expect(src).toContain('data-testid="admin-programs-view"')
  })

  it('⑥守卫锚点与职责边界（概览 vs 详情分层）', () => {
    // 与 R39 摘要粒度区分：本页为完整列表+操作详情，标注数据源
    expect(between(A_OPEN, B_OPEN)).toContain('application/list')
    expect(between(A_OPEN, B_OPEN)).toContain('applications.length')
    // 门面既有两方法零改（R39 守卫）
    expect(facade).toContain("listLogs: () => api.get('/api/log/list')")
    const assign = [...facade.matchAll(/Object\.assign\(apis,/g)]
    expect(assign.length).toBe(1)
    // 职责边界：本页非旧程序中心整页照抄，不含其编辑表单
    expect(src).not.toContain('scriptEdit')
    expect(src).not.toContain('agentForm')
  })

  it('⑦运行时真渲染：GET application/list 真被调用且真实列进 DOM，空数据才空态（R43-F1）', async () => {
    appsResponse = REAL_APPS
    const { host, app } = await mountPrograms()
    await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === '/api/program_center/application/list'), '未调 GET /api/program_center/application/list').toBe(true)
    expect(calls.some((c) => c.verb === 'post'), '本页不应有写请求').toBe(false)
    const text = host.textContent ?? ''
    for (const value of REAL_APPS.flatMap((a) => [a.name, a.createTime])) {
      expect(text, '真实列 ' + value + ' 未渲染进 DOM').toContain(value)
    }
    app.unmount(); host.remove()
    calls.length = 0
    appsResponse = []
    const { host: host2, app: app2 } = await mountPrograms()
    await flush()
    expect(host2.textContent ?? '', '空数据才应显示空态').toContain('暂无程序数据')
    app2.unmount(); host2.remove()
  })
})
