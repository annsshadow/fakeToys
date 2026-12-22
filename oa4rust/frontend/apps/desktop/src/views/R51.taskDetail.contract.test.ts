// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R51 PC 审批任务详情与真实数据源对齐契约。
 * 三点实证：domainFacades.getTaskDetail → GET /processplatform/service/processing/task/{id}
 * → processplatform_service_processing::task_id（lib.rs:1558-1575）→ x_task 9 列 row_to_json 全量序列化。
 * 真实列：id/title/work/activity/activity_token/person/task_status/start_time/end_time。
 * 端点不返回 processName/applicationName/creator/createTime，禁止把它们塞进 mock 自证。
 *
 * 断言形态（note 162 / 源码文本断言→行为断言收口）：
 * - 真调用/真挂载行为断言为主：门面真调用命中端点、真挂载三门面端点、真实字段进 DOM、缺值破折号占位。
 * - 无法行为化的源码级负向守卫（不直连 api、禁位置拆分、main.ts 路由未 redirect）保留为容忍空白正则并写理由：
 *   jsdom 无法断言「源码没写某代码」，且 main.ts 入口有副作用不可 import、路由未 export。
 * - 删除 fixture 自证（Object.keys/not.toHaveProperty 只锁测试自己的常量），由 DOM 真渲染 + 源码负向守卫覆盖。
 * - 删除内存变异元测试（本文件本来就没有），由外部注入反证覆盖。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ApprovalTaskDetail.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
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
  it('1 视图文件存在 + 源码级负向守卫（不直连 api、禁位置拆分、路由未 redirect）', () => {
    // 文件存在：无法行为化，保留（守卫视图未被删）。
    expect(has(), '详情视图必须存在').toBe(true)
    // 以下三条是「源码没写某代码」的负向守卫，jsdom 无法断言其反面；用容忍空白/引号的正则降低格式脆弱性。
    // 覆盖者说明：门面真调用命中端点（it2）+ 真挂载三端点（it3）+ 真渲染字段（it4/it5）已覆盖正向；
    // 这三条只锁「不得绕过门面直连 / 不得用位置拆分伪造字段 / 路由未被改 redirect」三个负向事实。
    const text = src()
    expect(text, '视图不得直连 api 字面端点').not.toMatch(/api\.\s*(?:get|post|put|delete)\s*\(/)
    expect(text, '禁 split 位置拆分').not.toMatch(/\.\s*split\s*\(/)
    expect(text, '禁 parts[n] 位置拆分').not.toMatch(/parts\s*\[\s*\d+\s*\]/)
    // main.ts 入口有副作用不可 import、路由未 export，无法真挂载断言，保留为容忍空白正则。
    expect(MAIN_TS, 'detail 路由被破坏').toMatch(/path\s*:\s*'\/approval\/detail\/:id'\s*,\s*name\s*:\s*'ApprovalTaskDetail'/)
    expect(MAIN_TS, 'detail 路由被 redirect').not.toMatch(/path\s*:\s*'\/approval\/detail\/:id'\s*,\s*redirect\s*:/)
  })

  it('2 门面 getTaskDetail 真调用命中真实 processing 端点', async () => {
    // 覆盖原 it3 门面真调用：真调用门面、断言发出的 GET 精确等于 DETAIL_PATH。
    const facade = await import(FACADE)
    const svc = facade.approvalTaskService as any
    await svc.getTaskDetail(DETAIL_ID)
    expect(calls).toEqual([{ verb: 'get', path: DETAIL_PATH }])
  })

  it('3 真挂载：视图根 testid + 三个门面端点都命中 + 详情加载零 POST', async () => {
    // 覆盖原 it1 的 data-testid / route.params.id / 三处门面调用接线断言：
    // 真挂载后从 DOM 读根 testid、从 calls 读三个门面实际发出的端点，不再读源码字符串。
    const { host, app } = await mountDetail()
    expect(host.querySelector('[data-testid="approval-task-detail-view"]'), '视图根 testid 未渲染').not.toBeNull()
    expect(calls.some((c) => c.verb === 'get' && c.path === DETAIL_PATH), '未调 getTaskDetail 真端点').toBe(true)
    expect(calls.some((c) => c.verb === 'get' && c.path.includes('/attachment/list/work/')), '未调 listAttachments 门面端点').toBe(true)
    expect(calls.some((c) => c.verb === 'get' && c.path.includes('/worklog/list/workorworkcompleted/')), '未调 listFlowLog 门面端点').toBe(true)
    expect(calls.filter((c) => c.verb === 'post').length, '详情加载禁止 POST').toBe(0)
    app.unmount(); host.remove()
  })

  it('4 真渲染：x_task 真实字段进 DOM、按分钟精度、中文状态、数据源说明', async () => {
    // 覆盖原 it2 的字段名/语义标签/数据源说明/?? '—' 断言 + 原 it4 前半：真挂载后 DOM 文本断言。
    const { host, app } = await mountDetail()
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
    // 伪字段不进 DOM：覆盖原 it2 的 not.toContain(basic.processName 等) 与 fixture 自证的「端点无此字段」意图。
    for (const fake of ['流程名称', '应用名称']) {
      expect(text, '端点无此字段，DOM 不得伪造：' + fake).not.toContain(fake + '：')
    }
    app.unmount(); host.remove()
  })

  it('5 缺值诚实占位：旧三字段空洞响应下标签仍渲染且破折号占位', async () => {
    // 覆盖原 it4 后半：空洞响应注入后，真实语义标签仍在 DOM 且值以破折号占位。
    detailResponse = { id: 'task-r51-beta' }
    const { host, app } = await mountDetail()
    const text = host.querySelector('[data-testid="task-basic"]')?.textContent ?? ''
    for (const label of ['当前环节', '处理人', '开始时间', '截止时间', '工作编号', '任务状态']) {
      expect(text, '缺值未诚实占位：' + label).toMatch(new RegExp(label + '\\s*—'))
    }
    app.unmount(); host.remove()
  })
})
