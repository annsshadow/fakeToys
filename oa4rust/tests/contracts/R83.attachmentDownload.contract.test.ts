// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R83（t311）PC 审批详情附件下载恒死链修复契约。
 * 根因：ApprovalTaskDetail.vue:51 <a :href="fileUrl(file)" :download="fileName(file)">，
 * fileUrl:140-149 仅认 file.url/link/downloadUrl；后端 u2_att_json(lib.rs:25184-25216)
 * 16 字段无这些 → 恒返回 '#' → 点击跳页顶无法下载。
 * 修法：仅改恒 '#' 分支——raw 为空且 file.id 存在时返回同源 download/{id} 路径。
 * 三点实证：门面 listAttachments GET attachment/list/work/{workId}（R78 已改 work 域）；
 * 后端 routes.rs:780 GET 真注册 + u2_att_json 无 url/link/downloadUrl；
 * download 端点 routes.rs:1257 GET、handler lib.rs:25884-25890 返回真 blob；
 * t275/t286 安全收口后普通下载要求会话 + 附件读归属门（u4_require_session /
 * u4_require_attachment_reader），仅 manage 版要求 u2_require_admin。
 * router routes.rs:1346 仅 .layer(Extension(pool)) 无全局 auth，门在各 handler。
 * id 域同域：列表 workId 同域（R78），下载用附件自身 id（xid→id）与 download/{id} 同域。
 * 中文文件名后端 attachment_disposition 已 UTF-8 编码（response.rs:292/479）。
 * mock 严格 16 真字段禁塞端点外字段自证（R41-F1/R43-F1）；
 * 真挂载 jsdom 断言 href 精确指向 download/{encodeURIComponent(id)} 非 '#'、download=fileName。
 */
import { readdirSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const CDIR = import.meta.dirname
const VIEW = resolve(CDIR, '../../frontend/apps/desktop/src/views/ApprovalTaskDetail.vue')
const VIEWS = resolve(CDIR, '../../frontend/apps/desktop/src/views')
const src = (): string => readFileSync(VIEW, 'utf8')
const FACADE = readFileSync(resolve(CDIR, '../../frontend/packages/apis/src/domainFacades.ts'), 'utf8')
const ROUTES = readFileSync(resolve(CDIR, '../../backend/crates/processplatform_assemble_surface/src/routes.rs'), 'utf8')
// C3 拆分后 handler 分散在族模块；C7 之后信封在 shared_http。
const SURFACE_SRC = resolve(CDIR, '../../backend/crates/processplatform_assemble_surface/src')
const LIB = readdirSync(SURFACE_SRC)
  .filter((f) => f.endsWith('.rs'))
  .sort()
  .map((f) => readFileSync(resolve(SURFACE_SRC, f), 'utf8'))
  .join('\n')
const RESP = readFileSync(resolve(CDIR, '../../backend/crates/shared_http/src/response.rs'), 'utf8')

const DOWNLOAD_PREFIX = '/processplatform/assemble/surface/attachment/download/'
// u2_att_json 16 真字段（lib.rs:25185-25215），禁塞 url/link/downloadUrl 等端点外字段自证。
const ATT = {
  id: 'att.r83/01 特殊',
  job: 'job-r83-01',
  name: '报告.docx',
  extension: 'docx',
  length: 2048,
  site: 'site-r83',
  type: 'ATTACHMENT',
  work: 'work-r83-01',
  workCompleted: null,
  completed: false,
  person: 'person-r83',
  application: 'app-r83',
  process: 'proc-r83',
  lastUpdatePerson: 'person-r83',
  createTime: '2026-12-03 09:00:00',
  updateTime: '2026-12-03 09:30:00',
}
const FIELD_KEYS = ['application','completed','createTime','extension','id','job','lastUpdatePerson','length','name','person','process','site','type','updateTime','work','workCompleted']
let attRows: any[] = [ATT]
const calls: Array<{ method: string; path: string }> = []

// t441：视图新增 useSession（指派/转办可见性），给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-r83', roles: [] } } }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-r83' } }),
  useRouter: () => ({ push: () => {} }),
}))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const isError = ref(false)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err; isError.value = true } finally { isLoading.value = false }
    })
    return { data, error, isLoading, isError, isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))
vi.mock('../../frontend/packages/apis/src/domainFacades', () => ({
  approvalTaskService: {
    getTaskDetail: (id: string) => {
      calls.push({ method: 'GET', path: 'task/' + id })
      return Promise.resolve({ success: true, data: { data: { id: 'task-r83', work: 'work-r83-01' } } })
    },
    listAttachments: (workId: string) => {
      calls.push({ method: 'GET', path: 'attachment/list/work/' + workId })
      return Promise.resolve({
        success: true,
        data: { data: attRows, count: attRows.length, size: attRows.length, type: 'success', message: '', date: '2026-12-03 09:30:00', spent: 0, position: 0 },
      })
    },
    listFlowLog: () => Promise.resolve({ success: true, data: { data: [] } }),
    saveFormData: () => Promise.resolve({ success: true, data: {} }),
    approveTask: () => Promise.resolve({ success: true, data: {} }),
    rejectTask: () => Promise.resolve({ success: true, data: {} }),
  },
}))
// vue ref 由下方真实导入（vi.mock 工厂不可直接引用外部变量）
import { ref } from 'vue'

beforeEach(() => { calls.length = 0; attRows = [ATT] })

async function mountView() {
  const { default: View } = await import('../../frontend/apps/desktop/src/views/ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 50; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

describe('R83 PC 审批详情附件下载恒死链修复 + jsdom 活断言', () => {
  it('1 三点实证：前端死链 → 门面 work 域 → 后端真注册，下载需会话与归属门', () => {
    const text = src()
    expect(text, '附件原生 <a> 链接').toContain(':href="fileUrl(file)"')
    expect(text, 'download 属性消费 fileName').toContain(':download="fileName(file)"')
    expect(text, 'fileUrl 同源判断保留').toContain('parsed.origin === window.location.origin')
    expect(FACADE, '门面 listAttachments work 域').toContain('listAttachments: (workId: string) =>')
    expect(FACADE, '门面 work 端点').toContain('attachment/list/work/')
    expect(ROUTES, '附件列表 GET 注册').toContain('.route("/processplatform/assemble/surface/attachment/list/work/{workId}", get(attachment_u2_list_work_work_id))')
    expect(ROUTES, '下载 GET 注册').toContain('.route("/processplatform/assemble/surface/attachment/download/{id}", get(attachment_u2b_download_id))')
    expect(LIB, 'u2_att_json 16 字段无 url').not.toMatch(/\("url"\.to_string\(\)/)
    expect(LIB, 'u2_att_json 无 link').not.toMatch(/\("link"\.to_string\(\)/)
    expect(LIB, 'u2_att_json 无 downloadUrl').not.toMatch(/\("downloadUrl"\.to_string\(\)/)
    const handler = LIB.slice(LIB.indexOf('pub async fn attachment_u2b_download_id('), LIB.indexOf('pub async fn attachment_u2b_download_stream('))
    expect(handler, '普通下载 handler 要求会话（t275/t286 安全收口）').toContain('shared::session::Session')
    expect(handler, '普通下载 handler 先过会话门').toContain('u4_require_session')
    expect(handler, '普通下载 handler 校附件读归属').toContain('u4_require_attachment_reader')
    expect(handler, '普通下载 handler 无 u2_require_admin').not.toContain('u2_require_admin')
    const manage = LIB.slice(LIB.indexOf('pub async fn attachment_u2b_download_manage('))
    expect(manage.slice(0, 400), 'manage 版才要求 admin').toContain('u2_require_admin')
    expect(ROUTES.slice(ROUTES.indexOf('pub fn router(')), 'router 仅池层、无全局 auth').toContain('.layer(Extension(pool))')
    expect(RESP, '中文文件名 UTF-8 编码').toContain('pub fn attachment_disposition(name: &str) -> String')
    expect(RESP, 'CJK 文件名单测佐证').toContain('filename*=UTF-8')
  })

  it('2 mock 严格 16 真字段，禁塞端点外字段自证', () => {
    expect(Object.keys(ATT).sort()).toEqual(FIELD_KEYS)
    for (const fake of ['url', 'link', 'downloadUrl', 'fileUrl', 'href', 'viewId', 'xid']) {
      expect(ATT, '端点无此字段，禁塞入 mock 自证：' + fake).not.toHaveProperty(fake)
    }
    expect(attRows).toEqual([ATT])
  })

  it('3 jsdom 决定性活断言：真 href 指向 download/{id} 非 #、download=fileName', async () => {
    const { host, app } = await mountView()
    expect(calls.some((c) => c.method === 'GET' && c.path.startsWith('attachment/list/work/')), '未调真实附件列表端点').toBe(true)
    const a = host.querySelector('a[download]') as HTMLAnchorElement | null
    expect(a, '附件链接未渲染').not.toBeNull()
    const href = a!.getAttribute('href') ?? ''
    expect(href, '不得为死链 #').not.toBe('#')
    expect(href, '须为同源 download 路径').toBe(DOWNLOAD_PREFIX + encodeURIComponent(ATT.id))
    expect(a!.getAttribute('download'), 'download 属性须为真实附件名').toBe(ATT.name)
    expect((a!.textContent ?? '').trim(), '链接文案须为真实附件名').toBe(ATT.name)
    app.unmount(); host.remove()
  })

  it('4 空附件空态 + fileUrl 仅改恒 # 分支（原始 url 兼容保留）', async () => {
    attRows = []
    const { host, app } = await mountView()
    expect(host.querySelector('a[download]'), '空附件不应渲染下载链接').toBeNull()
    expect(host.textContent ?? '', '空态文案缺失').toContain('暂无附件')
    app.unmount(); host.remove()
    const text = src()
    const start = text.indexOf('function fileUrl(')
    const end = text.indexOf('function flowText(', start)
    expect(start).toBeGreaterThanOrEqual(0)
    const block = text.slice(start, end)
    expect(block, 'id 兜底下载分支').toContain('file.id')
    expect(block, 'download 路径前缀').toContain('attachment/download/')
    expect(block, 'encodeURIComponent 编码').toContain('encodeURIComponent')
    expect(block, '原始 url 兼容').toContain('file.url')
    expect(block, '同源判断保留').toContain('window.location.origin')
  })

  it('5 R5/R51/R53b 守卫零回归：详情结构/门面/路由零改', () => {
    const text = src()
    for (const id of ['approval-task-detail-view', 'task-basic', 'task-form-attachments', 'task-flow-log', 'task-approval-actions']) {
      expect(text, '详情结构缺失：' + id).toContain(id)
    }
    for (const m of ['getTaskDetail', 'listAttachments', 'listFlowLog', 'saveFormData', 'approveTask', 'rejectTask']) {
      expect(text, '门面方法缺失：' + m).toContain('approvalTaskService.' + m)
    }
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    const r5 = readFileSync(resolve(VIEWS, 'R5.approvalDetail.contract.test.ts'), 'utf8')
    expect(r5, 'R5 守卫不得被硬锁原文篡改').toContain('data-testid="approval-task-detail-view"')
    expect(r5).toContain('approvalTaskService.listAttachments')
  })
})
