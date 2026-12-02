// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R29 P2-04 抄送我的待阅视图契约：/app/approval/cc 去 redirect 空壳。
 * 三分区：待阅概览 → 待阅列表 → 返回审批；R48 后端 read paging core 已扩 17 真列，
 * 标题/应用/流程按真字段按名渲染，缺失时破折号诚实占位；禁后端列名/伪造/位置拆分。
 * 运行时 jsdom 活断言：空洞注入必红，软化后可恢复。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false }
    })
    return { data, error, isLoading, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ApprovalCcView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const DONE_VIEW = readFileSync(resolve(VDIR, 'ApprovalDoneView.vue'), 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const tpl = () => {
  const t = src()
  return t.slice(t.indexOf('<template>'), t.lastIndexOf('</template>'))
}

const A_OPEN = '<section class="glass-card overview-section" role="region" aria-label="待阅概览">'
const B_OPEN = '<section class="glass-card list-section" role="region" aria-label="待阅列表">'
const C_OPEN = '<section class="glass-card back-section" role="region" aria-label="返回审批">'

function between(start: string, end: string): string {
  const text = tpl()
  const i = text.indexOf(start)
  const j = text.indexOf(end, i + start.length)
  if (i < 0) throw new Error('missing start anchor: ' + start)
  if (j < 0) throw new Error('missing end anchor: ' + end)
  if (j <= i) throw new Error('anchor order wrong: ' + start + ' / ' + end)
  return text.slice(i, j)
}
const overview = () => between(A_OPEN, B_OPEN)
const listing = () => between(B_OPEN, C_OPEN)
const back = () => between(C_OPEN, '</section>')

const READ_PATH = '/api/processplatform/assemble/surface/read/list/my/paging/1/size/20'
// 真实端点字段形状（PP_C_READ 17 列映射）：含 title/applicationName/processName/createTime，禁塞端点外字段。
const REAL_READ = [
  { id: 'cc-r48-alpha', title: 'R48-真实标题-待阅单', applicationName: '费用报销应用', processName: '报销审批流程', createTime: '2026-12-03 09:00', updateTime: '2026-12-03 10:00' },
]
let readResponse: unknown[] = REAL_READ
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => { calls.push({ verb: 'get', path: p }); if (p === READ_PATH) return Promise.resolve({ data: { data: readResponse } }); return Promise.resolve({ data: {} }) },
    post: (p: string, _b?: unknown) => { calls.push({ verb: 'post', path: p }); return Promise.resolve({ data: {} }) },
    put: (p: string, _b?: unknown) => { calls.push({ verb: 'put', path: p }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0; readResponse = REAL_READ })

describe('R29 PC 抄送我的待阅视图：三分区 + 诚实降级 + 门面真消费 + 四态无死控件', () => {
  it('1 三区块 role=region+aria-label 顺序正确且锚点切片非空（待阅概览→待阅列表→返回审批）', () => {
    expect(has(), '抄送待阅视图必须存在').toBe(true)
    const text = tpl()
    const i = text.indexOf(A_OPEN)
    const j = text.indexOf(B_OPEN)
    const k = text.indexOf(C_OPEN)
    expect(i, '待阅概览分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(j, '待阅列表分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(k, '返回审批分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(i).toBeLessThan(j)
    expect(j).toBeLessThan(k)
    expect(overview(), '概览切片为空').toContain('待阅概览')
    expect(listing(), '列表切片为空').toContain('待阅列表')
    expect(back(), '返回切片为空').toContain('返回审批')
    expect(text, '视图根 testid 缺失').toContain('data-testid="approval-cc-view"')
  })

  it('2 main.ts cc 路由真改 component，process 重定向全局清零，别名与兜底零回归', () => {
    expect(MAIN_TS, 'cc 路由未改 component').toMatch(/path: '\/app\/approval\/cc',\s*name: 'ApprovalCcView',\s*component: \(\) => import\('\.\/views\/ApprovalCcView\.vue'\),\s*meta: \{ title: '抄送我的' \}/)
    expect(MAIN_TS, 'cc 路由仍为 redirect').not.toMatch(/path: '\/app\/approval\/cc',\s*redirect:/)
    expect(MAIN_TS, '审批详情路由被破坏').toMatch(/path: '\/app\/approval\/detail\/:id',\s*name: 'ApprovalTaskDetail'/)
    expect(MAIN_TS, '已办路由被破坏').toMatch(/path: '\/app\/approval\/done',\s*name: 'ApprovalDoneView'/)
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/file'/g)].length, 'R31 channels component 化后 file redirect 基线 1→0').toBe(0)
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 条 admin 别名被改').toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })

  it('3 门面 listMyReads(page,size) 新增并命中已注册 GET 路径，Object.assign 只追加 approval 键内方法', async () => {
    const aStart = FACADE_SRC.indexOf('export const approvalTaskService')
    expect(aStart, 'approvalTaskService 门面缺失').toBeGreaterThanOrEqual(0)
    const aEnd = FACADE_SRC.indexOf('\n}', aStart)
    const aBlock = FACADE_SRC.slice(aStart, aEnd)
    expect(aBlock, 'approvalTaskService 未新增 listMyReads').toMatch(/listMyReads:\s*\(page:\s*number,\s*size:\s*number\)/)
    expect(aBlock, 'listMyReads 未用路径参数 page/size').toContain('read/list/my/paging/')
    expect(aBlock, '既有 listTodo 被改').toContain('listTodo:')
    expect(aBlock, '既有 listDone 被改').toContain('listDone:')
    expect(aBlock, '既有 urgeTask 被改').toContain('urgeTask:')
    expect(FACADE_SRC, 'workbench 键被改').toContain('workbench: workbenchService')
    expect(FACADE_SRC, 'approval 键被改').toContain('approval: approvalTaskService')
    expect(FACADE_SRC, 'org 键被改').toContain('org: orgPersonService')
    expect(FACADE_SRC, 'content 键被改').toContain('content: contentCenterService')
    const facade = await import(FACADE)
    const svc = facade.approvalTaskService as any
    await svc.listMyReads(3, 15)
    expect(calls).toEqual([{ verb: 'get', path: '/api/processplatform/assemble/surface/read/list/my/paging/3/size/15' }])
  })

  it('4 字段按名诚实渲染：标题/应用/流程真字段按名取，缺失破折号占位，禁后端列名/伪造/位置拆分', () => {
    expect(has()).toBe(true)
    const text = src()
    const b = listing()
    expect(b, '记录号未按名 id 显示').toContain('row.id')
    expect(b, '时间未按名 createTime??updateTime 取值').toContain('row.createTime ?? row.updateTime')
    expect(b, '标题未按名 title 渲染').toContain('row.title')
    expect(b, '应用未按名 applicationName 渲染').toContain('row.applicationName')
    expect(b, '流程未按名 processName 渲染').toContain('row.processName')
    expect(b, '标题缺失须破折号回退').toContain("row.title ?? '—'")
    expect(b, '应用缺失须破折号回退').toContain("row.applicationName ?? '—'")
    expect(b, '流程缺失须破折号回退').toContain("row.processName ?? '—'")
    expect(b, '禁后端 SELECT 列名伪造').not.toMatch(/row\.(xtitle|xapplicationName|xprocessName)\b/)
    expect(overview(), '未声明缺失占位策略').toContain('缺失时以破折号占位')
    expect(text, '禁 split 位置拆分').not.toMatch(/\.split\(/)
    expect(text, '禁 parts[n] 位置拆分').not.toMatch(/parts\[\d+\]/)
    expect(text, '禁伪造固定 id').not.toMatch(/read-\d+|task-\d+|view-\d+|msg-\d+/)
    expect(text, '禁造假成功').not.toMatch(/操作成功|保存成功/)
  })

  it('5 四态严格相邻链 + 错误态重试 + 无死筛选控件（R24-F1/R16b-F2）', () => {
    expect(has()).toBe(true)
    const text = src()
    const b = listing()
    const openings: Array<{ line: string; idx: number }> = []
    b.split('\n').forEach((line, idx) => {
      if (/v-if=|v-else-if=|v-else/.test(line)) openings.push({ line, idx })
    })
    expect(openings.length, '四态链条数不足').toBeGreaterThanOrEqual(4)
    expect(openings[0].line, '首态须 loading v-if').toContain('v-if=')
    expect(openings[0].line, 'loading 须 role=status').toContain('role="status"')
    expect(openings[1].line, '第二态须 error v-else-if').toContain('v-else-if=')
    expect(openings[1].line, 'error 须 role=alert').toContain('role="alert"')
    expect(openings[2].line, '第三态须 empty v-else-if').toContain('v-else-if=')
    expect(openings[2].line, 'empty 须 role=status').toContain('role="status"')
    expect(openings[3].line, '第四态须正常 v-else').toContain('v-else')
    expect(openings[1].idx, 'error 未紧随 loading').toBe(openings[0].idx + 1)
    expect(openings[2].idx, 'empty 未紧随 error').toBe(openings[1].idx + 1)
    expect(openings[3].idx, '正常态未紧随 empty').toBe(openings[2].idx + 1)
    expect(b, '缺加载态文案').toContain('加载中')
    expect(b, '缺空态文案').toContain('暂无')
    expect(b, '正常态缺列表渲染').toContain('v-for')
    const errStart = b.indexOf('role="alert"')
    const errBlock = b.slice(errStart, b.indexOf('</div>', errStart))
    expect(errBlock, '错误态缺重试按钮').toMatch(/@click="reload"/)
    expect(text, 'reload 未真调用 invalidateQueries').toMatch(/function reload\(\)[^}]*invalidateQueries/)
    expect(b, '正常态缺按名渲染').toContain('v-for="row in rows"')
    expect(text, '不得做无法兑现的筛选控件').not.toMatch(/<select|type="checkbox"|按结果筛选|按应用筛选/)
  })

  it('6 返回审批真指向待我审批，历史视图与门面守卫锚点原样', () => {
    expect(has()).toBe(true)
    const c = back()
    expect(c, '未指向待我审批').toContain('/app/approval/todo')
    expect(c, '不是 router-link').toContain('<router-link')
    expect(DONE_VIEW, 'ApprovalDoneView 历史视图被改').toContain('data-testid="approval-done-view"')
    expect(DONE_VIEW, 'R16c 诚实说明被改').toContain('数据源暂不提供办理结果')
    expect(MAIN_TS, '审批待办路由被破坏').toMatch(/path: '\/app\/approval\/todo',\s*name: 'ApprovalTodo'/)
    expect(FACADE_SRC, '门面导出被破坏').toContain('export const approvalTaskService')
  })

  async function mountCc() {
    const { default: View } = await import('./ApprovalCcView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
    app.mount(host)
    for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
    return { host, app }
  }

  it('7 运行时真渲染：listMyReads 真调 GET 且 17 真列标题/应用/流程进 DOM，零 POST（空洞注入必红）', async () => {
    const { host, app } = await mountCc()
    expect(calls.some((c) => c.verb === 'get' && c.path === READ_PATH), '未调待阅真端点').toBe(true)
    expect(calls.filter((c) => c.verb === 'post').length, '待阅页禁止 POST').toBe(0)
    const row = host.querySelector('[data-testid="approval-cc-row"]')
    expect(row, '待阅行未渲染').not.toBeNull()
    const text = row?.textContent ?? ''
    for (const value of [REAL_READ[0].title, REAL_READ[0].applicationName, REAL_READ[0].processName]) {
      expect(text, '真实字段未渲染：' + value).toContain(value)
    }
    expect(text).toContain('记录号：cc-r48-alpha')
    expect(text).toContain('记录时间：2026-12-03 09:00')
    readResponse = [{ id: 'cc-r48-beta', createTime: '2026-12-03 11:00' }]
    const { host: host2, app: app2 } = await mountCc()
    const row2 = host2.querySelector('[data-testid="approval-cc-row"]')
    expect(row2?.textContent ?? '').toContain('标题：—')
    expect(row2?.textContent ?? '').toContain('应用：—')
    expect(row2?.textContent ?? '').toContain('流程：—')
    app2.unmount(); host2.remove()
    app.unmount(); host.remove()
  })

  it('8 空数组空态：listMyReads 返回 [] 显示暂无待阅记录且零 POST', async () => {
    readResponse = []
    const { host, app } = await mountCc()
    expect(host.textContent ?? '').toContain('暂无待阅记录')
    expect(calls.filter((c) => c.verb === 'post').length, '待阅页禁止 POST').toBe(0)
    app.unmount(); host.remove()
  })
})
