// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R51 PC 审批任务详情与真实数据源对齐契约。
 * 三点实证：domainFacades.getTaskDetail → GET /processplatform/service/processing/task/{id}
 * → processplatform_service_processing::task_id（lib.rs:1558-1575）→ x_task 9 列 row_to_json 全量序列化。
 * 真实列：id/title/work/activity/activity_token/person/task_status/start_time/end_time。
 * 端点不返回 processName/applicationName/creator/createTime，禁止把它们塞进 mock 自证。
 * 运行时 jsdom 活断言：真实列进 DOM；空洞注入必红，软化后可恢复。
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

const DETAIL_ID = 'task-r51-alpha'
const DETAIL_PATH = '/processplatform/service/processing/task/' + DETAIL_ID
// 真实 x_task 9 列（row_to_json 原样输出 snake_case 列名），禁止端点外字段。
const REAL_DETAIL = {
  id: DETAIL_ID,
  title: 'R51-真实标题-审批任务',
  work: 'work-r51-01',
  activity: '财务复核',
  activity_token: 'token-r51',
  person: '审批人甲',
  task_status: 'active',
  start_time: '2026-12-03 09:30:00',
  end_time: '2026-12-04 18:00:00',
}
let detailResponse: any = REAL_DETAIL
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
  useRoute: () => ({ params: { id: DETAIL_ID } }),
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
      return Promise.resolve({ data: {} })
    },
    post: (p: string, _b?: unknown) => { calls.push({ verb: 'post', path: p }); return Promise.resolve({ data: {} }) },
    put: (p: string, _b?: unknown) => { calls.push({ verb: 'put', path: p }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0; detailResponse = REAL_DETAIL })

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

describe('R51 PC 审批任务详情：与 x_task 真实 9 列对齐 + 诚实降级 + 门面真消费', () => {
  it('1 详情视图存在且 detail 路由/:id 与门面调用零回归（R5 守卫不软化）', () => {
    expect(has(), '详情视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="approval-task-detail-view"')
    expect(text, '从路由参数读取任务 ID').toContain('route.params.id')
    expect(text, '详情数据必须走门面').toContain('approvalTaskService.getTaskDetail')
    expect(text, '附件仍走门面').toContain('approvalTaskService.listAttachments')
    expect(text, '流转仍走门面').toContain('approvalTaskService.listFlowLog')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(MAIN_TS, 'detail 路由被破坏').toMatch(/path: '\/approval\/detail\/:id',\s*name: 'ApprovalTaskDetail'/)
    expect(MAIN_TS, 'detail 路由被 redirect').not.toMatch(/path: '\/approval\/detail\/:id',\s*redirect:/)
  })

  it('2 字段按真实列语义命名渲染：title/activity/person/start_time/task_status/work/end_time，禁伪字段与位置拆分', () => {
    expect(has()).toBe(true)
    const text = src()
    for (const field of ['basic.title', 'basic.activity', 'basic.person', 'basic.start_time', 'basic.task_status', 'basic.work', 'basic.end_time']) {
      expect(text, '真实列未按名消费：' + field).toContain(field)
    }
    for (const fake of ['basic.processName', 'basic.applicationName', 'basic.creator', 'basic.createTime']) {
      expect(text, '端点无此字段，禁止伪造：' + fake).not.toContain(fake)
    }
    for (const label of ['当前环节', '处理人', '任务状态', '开始时间', '截止时间', '工作编号']) {
      expect(text, '真实语义标签缺失：' + label).toContain(label)
    }
    expect(text, '数据源限制须诚实说明').toContain('数据源不提供应用名称、流程名称、创建时间')
    expect(text, '缺值须破折号占位').toContain("?? '—'")
    expect(text, '禁 split 位置拆分').not.toMatch(/\.split\(/)
    expect(text, '禁 parts[n] 位置拆分').not.toMatch(/parts\[\d+\]/)
  })

  it('3 门面 getTaskDetail 命中真实 service/processing 端点，mock 形状不含端点外字段', async () => {
    const facade = await import(FACADE)
    const svc = facade.approvalTaskService as any
    await svc.getTaskDetail(DETAIL_ID)
    expect(calls).toEqual([{ verb: 'get', path: DETAIL_PATH }])
    expect(Object.keys(REAL_DETAIL).sort()).toEqual(['activity', 'activity_token', 'end_time', 'id', 'person', 'start_time', 'task_status', 'title', 'work'])
    expect(REAL_DETAIL).not.toHaveProperty('processName')
    expect(REAL_DETAIL).not.toHaveProperty('applicationName')
    expect(REAL_DETAIL).not.toHaveProperty('creator')
    expect(REAL_DETAIL).not.toHaveProperty('createTime')
  })

  it('4 运行时真渲染：x_task 真实字段进 DOM、零 POST；旧三字段空洞注入必红', async () => {
    const { host, app } = await mountDetail()
    expect(calls.some((c) => c.verb === 'get' && c.path === DETAIL_PATH), '未调详情真端点').toBe(true)
    expect(calls.filter((c) => c.verb === 'post').length, '详情加载禁止 POST').toBe(0)
    const basic = host.querySelector('[data-testid="task-basic"]')
    expect(basic, '基本信息区未渲染').not.toBeNull()
    const text = basic?.textContent ?? ''
    for (const value of [REAL_DETAIL.title, REAL_DETAIL.activity, REAL_DETAIL.person, REAL_DETAIL.work]) {
      expect(text, '真实字段未渲染：' + value).toContain(value)
    }
    expect(text, '开始时间按分钟精度渲染').toContain('2026-12-03 09:30')
    expect(text, '截止时间按分钟精度渲染').toContain('2026-12-04 18:00')
    expect(text, '任务状态渲染中文').toContain('进行中')
    expect(text, '数据源限制说明未进 DOM').toContain('数据源不提供应用名称、流程名称、创建时间')

    detailResponse = { id: 'task-r51-beta' }
    const { host: host2, app: app2 } = await mountDetail()
    const text2 = host2.querySelector('[data-testid="task-basic"]')?.textContent ?? ''
    for (const label of ['当前环节', '处理人', '开始时间', '截止时间', '工作编号', '任务状态']) {
      expect(text2, '缺值未诚实占位：' + label).toMatch(new RegExp(label + '\\s*—'))
    }
    app2.unmount(); host2.remove()
    app.unmount(); host.remove()
  })
})
