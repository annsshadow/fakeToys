// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R53b PC 审批详情流转记录与真实 work 域数据源对齐契约。
 * 三点实证：domainFacades.listFlowLog → GET /assemble/surface/worklog/list/workorworkcompleted/{workId}
 * → routes.rs:729 get(worklog_list_workorworkcompleted_workOrWorkCompleted)
 * → lib.rs:24694 handler SELECT 12 列 WHERE xwork=$1（work 域，匹配前端 basic.work）。
 * 真实列：id/job/work/workCompleted/title/person/identity/activity/activityName/activityType/createTime/updateTime。
 * 端点不返回 text/opinion/description/status/source，禁止塞进 mock 自证（R47-F1）。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ApprovalTaskDetail.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const TASK_ID = 'task-r53b-alpha'
const WORK_ID = 'work-r53b-alpha'
const DETAIL_PATH = '/processplatform/service/processing/task/' + TASK_ID
const FLOW_PREFIX = '/processplatform/assemble/surface/worklog/list/workorworkcompleted/'
// 真实 PP_C_WORKLOG 12 列；三行分别以 title/activityName/person 为主，验证按名渲染。
const REAL_FLOW = [
  { id: 'fl-1', job: 'job-r53b-01', work: WORK_ID, workCompleted: '', title: 'R53-提交申请', person: '', identity: '', activity: '', activityName: '', activityType: '', createTime: '2026-12-03 09:00', updateTime: '2026-12-03 09:00' },
  { id: 'fl-2', job: 'job-r53b-01', work: WORK_ID, workCompleted: '', title: '', person: '', identity: '', activity: '', activityName: 'R53-财务复核', activityType: '', createTime: '2026-12-03 10:00', updateTime: '2026-12-03 10:00' },
  { id: 'fl-3', job: 'job-r53b-01', work: WORK_ID, workCompleted: '', title: '', person: 'R53-审批人甲', identity: '', activity: '', activityName: '', activityType: '', createTime: '2026-12-03 11:00', updateTime: '2026-12-03 11:00' },
]
const DETAIL = { id: TASK_ID, title: 'R53-详情', work: WORK_ID }
let detailResponse: any = DETAIL
let flowResponse: any = REAL_FLOW
const calls: Array<{ verb: string; path: string }> = []

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const isError = ref(false)
    const isFetching = ref(false)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err; isError.value = true } finally { isLoading.value = false; isFetching.value = false }
    })
    return { data, error, isLoading, isError, isFetching, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))
vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: TASK_ID } }),
  useRouter: () => ({ push: () => {} }),
}))
// t441：视图新增 useSession（指派/转办可见性），给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-contract', roles: [] } } }),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      calls.push({ verb: 'get', path: p })
      if (p === DETAIL_PATH) return Promise.resolve({ data: { data: detailResponse } })
      if (p.startsWith(FLOW_PREFIX)) return Promise.resolve({ data: { data: flowResponse } })
      return Promise.resolve({ data: {} })
    },
    post: (p: string, _b?: unknown) => { calls.push({ verb: 'post', path: p }); return Promise.resolve({ data: {} }) },
    put: (p: string, _b?: unknown) => { calls.push({ verb: 'put', path: p }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0; detailResponse = DETAIL; flowResponse = REAL_FLOW })

async function mountDetail() {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

describe('R53b PC 审批详情流转记录：work 域端点 + 真实 12 列按名真渲染', () => {
  it('1 视图/路由/门面零回归；门面只走 workorworkcompleted，原 job 路径清零（R5 守卫不软化）', () => {
    expect(has(), '详情视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="approval-task-detail-view"')
    expect(text, '详情数据必须走门面').toContain('approvalTaskService.getTaskDetail')
    expect(text, '流转必须走门面').toContain('approvalTaskService.listFlowLog')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(MAIN_TS, 'detail 路由被破坏').toMatch(/path: '\/approval\/detail\/:id',\s*name: 'ApprovalTaskDetail'/)
    expect(MAIN_TS, 'detail 路由被 redirect').not.toMatch(/path: '\/approval\/detail\/:id',\s*redirect:/)
    expect(FACADE_SRC, '门面未走 work 域端点').toContain('worklog/list/workorworkcompleted/')
    expect(FACADE_SRC, '原 job 端点未清零').not.toContain('worklog/list/job/')
  })

  it('2 flowText 按真列 title/activityName/person/activity 按名取值，禁端点外字段与位置拆分', () => {
    expect(has()).toBe(true)
    const text = src()
    const s = text.indexOf('function flowText(')
    const e = text.indexOf('\n}', s)
    expect(s, 'flowText 缺失').toBeGreaterThan(-1)
    const flowBlock = text.slice(s, e > s ? e : undefined)
    for (const field of ['row.title', 'row.activityName', 'row.person', 'row.activity']) {
      expect(flowBlock, '真实列未按名消费：' + field).toContain(field)
    }
    for (const fake of ['row.text', 'row.opinion', 'row.description', 'row.name', 'status', 'source']) {
      expect(flowBlock, '端点无此字段，禁止伪造/读取：' + fake).not.toContain(fake)
    }
    expect(flowBlock, '缺值须诚实占位').toContain('—')
    expect(flowBlock, '禁 split 位置拆分').not.toMatch(/\.split\(/)
    expect(flowBlock, '禁位置索引').not.toMatch(/\[\d\]/)
  })

  it('3 门面 listFlowLog 命中真实 work 域端点；mock 严格真实 12 列无端点外字段', async () => {
    const facade = await import(FACADE)
    const svc = facade.approvalTaskService as any
    await svc.listFlowLog(WORK_ID)
    expect(calls).toEqual([{ verb: 'get', path: FLOW_PREFIX + WORK_ID }])
    for (const row of REAL_FLOW) {
      expect(Object.keys(row).sort()).toEqual(['activity', 'activityName', 'activityType', 'createTime', 'id', 'identity', 'job', 'person', 'updateTime', 'work', 'workCompleted', 'title'].sort())
      for (const fake of ['text', 'opinion', 'description', 'status', 'source']) expect(row).not.toHaveProperty(fake)
    }
  })

  it('4 运行时真渲染：三真列进 DOM、零 POST、走 work 域；空数组空态', async () => {
    const { host, app } = await mountDetail()
    expect(calls.some((c) => c.verb === 'get' && c.path === DETAIL_PATH), '未调详情真端点').toBe(true)
    expect(calls.some((c) => c.verb === 'get' && c.path.startsWith(FLOW_PREFIX)), '未调 work 域流转端点').toBe(true)
    expect(calls.filter((c) => c.verb === 'post').length, '加载禁止 POST').toBe(0)
    const flow = host.querySelector('[data-testid="task-flow-log"]')
    expect(flow, '流转区未渲染').not.toBeNull()
    const text = flow?.textContent ?? ''
    for (const value of ['R53-提交申请', 'R53-财务复核', 'R53-审批人甲']) {
      expect(text, '真实流转字段未渲染：' + value).toContain(value)
    }
    app.unmount(); host.remove()

    flowResponse = []
    const { host: host2, app: app2 } = await mountDetail()
    const text2 = host2.querySelector('[data-testid="task-flow-log"]')?.textContent ?? ''
    expect(text2, '空数组未诚实空态').toContain('暂无流转记录')
    expect(text2, '空态不得残留真值').not.toContain('R53-提交申请')
    app2.unmount(); host2.remove()
  })
})
