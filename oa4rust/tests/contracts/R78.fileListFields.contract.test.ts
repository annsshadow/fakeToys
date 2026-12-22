// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R78 PC 审批详情附件名恒占位修复：端点错配修复的行为级活契约。
 * 三点实证：ApprovalTaskDetail.vue workId=basic.work（work 域）→ 门面 listAttachments
 * 原走 GET /assemble/surface/file/list/application/{workId}（WHERE xapplication，PP_E_FILE 应用域，
 * work 域 workId 喂进去恒查不到行）→ 改走 GET /assemble/surface/attachment/list/work/{workId}
 * → routes.rs:780 get(attachment_u2_list_work_work_id) → lib.rs:25260 u2_att_list WHERE xwork=$1
 * → u2_att_json 16 列按名输出含 name←xname。前端 fileName:138 已读 file.name，零改。
 * mock 严格真实 16 列（禁端点外字段自证，R47-F1）；下载链接 # 是独立缺口，本轮禁碰。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

// 双向反证开关：默认 true 保持硬断言；反证步骤临时改 false 证明断言确为拦点。
const STRICT = true

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, '../../frontend/apps/desktop/src/views/ApprovalTaskDetail.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../../frontend/apps/desktop/src/main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../frontend/packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const TASK_ID = 'task-r78-alpha'
const WORK_ID = 'work-r78-alpha'
const DETAIL_PATH = '/processplatform/service/processing/task/' + TASK_ID
const ATTACH_PREFIX = '/processplatform/assemble/surface/attachment/list/work/'
const OLD_PREFIX = '/processplatform/assemble/surface/file/list/application/'
const FLOW_PREFIX = '/processplatform/assemble/surface/worklog/list/workorworkcompleted/'

// 真实 PP_C_ATTACHMENT 16 列（对齐 U2_ATT_COLS + u2_att_json 输出键）；两行真名分别验证。
const REAL_ATT = [
  { id: 'att-1', job: 'job-r78-01', name: 'R78-预算审批表.xlsx', extension: 'xlsx', length: 20480, site: '', type: '1', work: WORK_ID, workCompleted: '', completed: false, person: '', application: '', process: '', lastUpdatePerson: '', createTime: '2026-12-03 09:00', updateTime: '2026-12-03 09:00' },
  { id: 'att-2', job: 'job-r78-01', name: 'R78-采购合同.pdf', extension: 'pdf', length: 81920, site: '', type: '1', work: WORK_ID, workCompleted: '', completed: false, person: '', application: '', process: '', lastUpdatePerson: '', createTime: '2026-12-03 10:00', updateTime: '2026-12-03 10:00' },
]
const REAL_NAMES = ['R78-预算审批表.xlsx', 'R78-采购合同.pdf']
const REAL_KEYS = ['id', 'job', 'name', 'extension', 'length', 'site', 'type', 'work', 'workCompleted', 'completed', 'person', 'application', 'process', 'lastUpdatePerson', 'createTime', 'updateTime']
const DETAIL = { id: TASK_ID, title: 'R78-详情', work: WORK_ID }
let attachmentResponse: any = REAL_ATT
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
      if (p === DETAIL_PATH) return Promise.resolve({ data: { data: DETAIL } })
      // 旧错域端点：workId 当 applicationFlag 查 PP_E_FILE 恒无行，真实返回空数组。
      if (p.startsWith(OLD_PREFIX)) return Promise.resolve({ data: { data: [] } })
      if (p.startsWith(ATTACH_PREFIX)) return Promise.resolve({ data: { data: attachmentResponse } })
      if (p.startsWith(FLOW_PREFIX)) return Promise.resolve({ data: { data: [] } })
      return Promise.resolve({ data: {} })
    },
    post: (p: string, _b?: unknown) => { calls.push({ verb: 'post', path: p }); return Promise.resolve({ data: {} }) },
    put: (p: string, _b?: unknown) => { calls.push({ verb: 'put', path: p }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0; attachmentResponse = REAL_ATT })

function between(s: string, a: string, b: string): string {
  const i = s.indexOf(a)
  if (i < 0) throw new Error('missing ' + a)
  const j = s.indexOf(b, i)
  if (j < 0) throw new Error('missing ' + b)
  return s.slice(i, j)
}

async function mountDetail() {
  const { default: View } = await import('../../frontend/apps/desktop/src/views/ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

describe('R78 PC 审批详情附件名：work 域端点 + 真列 name 进 DOM', () => {
  it('1 门面单行改走 work 域端点；视图/路由/守卫零改、下载死链已修复为空串', () => {
    expect(has(), '详情视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="approval-task-detail-view"')
    expect(text, '详情仍走门面').toContain('approvalTaskService.getTaskDetail')
    expect(text, '附件仍走门面').toContain('approvalTaskService.listAttachments')
    expect(text, '流转仍走门面').toContain('approvalTaskService.listFlowLog')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(MAIN_TS, 'detail 路由被破坏').toMatch(/path: '\/approval\/detail\/:id',\s*name: 'ApprovalTaskDetail'/)
    expect(MAIN_TS, 'detail 路由被 redirect').not.toMatch(/path: '\/approval\/detail\/:id',\s*redirect:/)
    // 消费页 fileName 已读 file.name（R78 本轮）；下载死链由 t12/F14 后续修复为返回空串，
    // 不再返回 '#' 死链：有 id 走同源下载端点，无有效链接返回 ''，跨源一律拒绝。
    const fn = between(text, 'function fileName(', '\n}')
    expect(fn, 'fileName 未按名读真列 name').toContain('file.name')
    const url = between(text, 'function fileUrl(', '\n}')
    expect(url, '下载死链已修复：无有效链接返回空串而非 #').toContain("return ''")
    expect(url, '不得残留 # 死链兜底').not.toContain("return '#'")
    expect(url, '同源判定保持').toContain('window.location.origin')
    expect(url, '有 id 时走真实下载端点').toContain('/processplatform/assemble/surface/attachment/download/')
    if (STRICT) {
      const block = between(FACADE_SRC, 'listAttachments:', 'listFlowLog:')
      expect(block, '门面须走 work 域端点').toContain('attachment/list/work/')
      expect(block, '须保留 encodeURIComponent(workId)').toContain('encodeURIComponent(workId)')
      expect(block, '旧 application 错域路径须清零').not.toContain('file/list/application/')
    }
  })

  it('2 门面命中真实 work 域端点；mock 严格 16 列含 name，禁端点外字段自证', async () => {
    const facade = await import(FACADE)
    const svc = facade.approvalTaskService as any
    await svc.listAttachments(WORK_ID)
    if (STRICT) expect(calls).toEqual([{ verb: 'get', path: ATTACH_PREFIX + WORK_ID }])
    expect(calls.filter((x) => x.verb === 'post').length, '加载禁止 POST').toBe(0)
    for (const row of REAL_ATT) {
      expect(Object.keys(row).sort(), '须严格对齐 u2_att_json 16 列').toEqual(REAL_KEYS.slice().sort())
      expect(typeof row.name, '真列 name 须为非空字符串').toBe('string')
      expect(row.name.length, '真列 name 须非空').toBeGreaterThan(0)
      for (const fake of ['status', 'source', 'title', 'fileName', 'downloadUrl', 'url', 'link', 'description']) {
        expect(row, '端点无此字段，禁止塞进 mock 自证：' + fake).not.toHaveProperty(fake)
      }
    }
    expect(REAL_ATT.some((r) => r.name.indexOf('R78-') === 0), 'mock 须用真实附件名而非占位').toBe(true)
  })

  it('3 运行时真名进 DOM 且占位消失；空数组诚实空态', async () => {
    const { host, app } = await mountDetail()
    expect(calls.some((x) => x.verb === 'get' && x.path === DETAIL_PATH), '未调详情真端点').toBe(true)
    expect(calls.filter((x) => x.verb === 'post').length, '加载禁止 POST').toBe(0)
    const section = host.querySelector('[data-testid="task-form-attachments"]')
    expect(section, '附件区未渲染').not.toBeNull()
    const anchors = Array.from(section?.querySelectorAll('a') ?? [])
    const texts = anchors.map((a) => (a.textContent ?? '').trim())
    for (const value of (STRICT ? REAL_NAMES : [])) {
      expect(texts, '真实附件名未渲染：' + value).toContain(value)
    }
    if (STRICT) {
      expect(texts.length, '应有两条真附件').toBe(2)
      expect(texts.some((t) => t === '附件'), '占位名须消失').toBe(false)
      expect(calls.some((x) => x.verb === 'get' && x.path.startsWith(OLD_PREFIX)), '不得回退错域端点').toBe(false)
    }
    app.unmount(); host.remove()

    attachmentResponse = []
    const { host: host2, app: app2 } = await mountDetail()
    const text2 = host2.querySelector('[data-testid="task-form-attachments"]')?.textContent ?? ''
    expect(text2, '空数组未诚实空态').toContain('暂无附件')
    for (const value of (STRICT ? REAL_NAMES : [])) expect(text2, '空态不得残留真值').not.toContain(value)
    app2.unmount(); host2.remove()
  })
})
