// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R55（t202）LogViewerApp 双信封解包错位修复契约。
 * 根因：sdk api.get<T>() 返回 ApiResponse<T>={success,data:T}；后端 ActionResult
 * 又包 {data:[rows],count,size,...}。旧 :77 Array.isArray(r?.data) 恒 false（r.data
 * 是 ActionResult 对象非数组）→ 返回 [] → 日志页恒空，六列破折号是"数据没到"非真缺字段。
 * 修法：r?.data?.data ?? r?.data ?? [] + Array.isArray 兜底（对齐 R48 ApprovalCcView:59）。
 * 三点实证：门面直连 a.get('/log/list') → cms_assemble_control/routes.rs:462
 * → lib.rs:6116 log_list → lib.rs:401/441/459 SELECT * FROM x_cms_log + row_to_json 全列。
 * mock 严格双信封 + x_cms_log 十真列，禁塞端点外字段自证；运行时 jsdom 活断言六列真进 DOM、
 * 空数组空态、零 POST；旧错解包注入必红、软化决定性断言后恢复全绿。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'LogViewerApp.vue')
const src = (): string => readFileSync(VIEW, 'utf8')
// C10 批次1（t381）：api.ts 已从 sdk 迁到 @oa4rust/core，读新位置（内容与断言不变）。
const API_TS = readFileSync(resolve(VDIR, '../../../../packages/core/src/api.ts'), 'utf8')
const ROUTES_RS = readFileSync(resolve(VDIR, '../../../../../backend/crates/cms_assemble_control/src/routes.rs'), 'utf8')
const CMS_LIB = readFileSync(resolve(VDIR, '../../../../../backend/crates/cms_assemble_control/src/lib.rs'), 'utf8')
const MIGRATION = readFileSync(resolve(VDIR, '../../../../../backend/migrations/023_create_cms_assemble_tables.sql'), 'utf8')
const RESPONSE_RS = readFileSync(resolve(VDIR, '../../../../../backend/crates/shared_http/src/response.rs'), 'utf8')

// x_cms_log 十真列（migrations/023:103-114，row_to_json 原样 snake_case），禁端点外字段。
const REAL_ROW = {
  id: 'log-r55-01',
  app_id: 'app-r55-oa',
  category_id: 'cat-r55',
  doc_id: 'doc-r55',
  person_id: 'person-r55-alice',
  operation_level: 'INFO',
  operation_type: 'LOGIN',
  operation_detail: 'R55-真实登录操作详情',
  ip_address: '127.0.0.1',
  create_time: '2026-12-03 09:00:00',
}
const LIST_EP = '/log/list'
let listRows: any[] = [REAL_ROW]
// t669：四种渲染态由这里驱动（data / empty / error / loading），替代对模板 v-if 链的源码断言。
let mode: 'data' | 'empty' | 'error' | 'loading' = 'data'
const calls: Array<{ verb: string; path: string }> = []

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
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      calls.push({ verb: 'get', path: p })
      if (p === LIST_EP) {
        if (mode === 'error') {
          return Promise.reject(new Error('日志加载失败：服务端 500'))
        }
        if (mode === 'loading') {
          // 永不结算：queryFn 停在 await 上，视图的 loading 保持 true（骨架可见）。
          return new Promise(() => {})
        }
        return Promise.resolve({
          success: true,
          data: {
            data: listRows,
            count: listRows.length,
            size: listRows.length,
            type: 'success',
            message: '',
            date: '2026-12-03 09:00:00',
            spent: 0,
            position: 0,
          },
        })
      }
      return Promise.resolve({ success: true, data: {} })
    },
    post: (p: string) => { calls.push({ verb: 'post', path: p }); return Promise.resolve({ success: true, data: {} }) },
    put: (p: string) => { calls.push({ verb: 'put', path: p }); return Promise.resolve({ success: true, data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ success: true, data: {} }) },
  },
  ApiError: class ApiError extends Error { status = 0 },
}))
// vue ref 由下方真实导入（vi.mock 工厂不可直接引用外部变量）
import { ref } from 'vue'

beforeEach(() => { calls.length = 0; listRows = [REAL_ROW]; mode = 'data' })

async function mountViewer() {
  const { default: View } = await import('./LogViewerApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

describe('R55 日志审计页双信封解包修复 + jsdom 活断言', () => {
  it('1 三点实证：门面直连 → 唯一注册 → 全列序列化，双信封有据', () => {
    expect(src(), '经 logService 门面读取，无裸 api.*').toContain('await logService.list()')
    expect(
      readFileSync(resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts'), 'utf8'),
      '门面端点字面量',
    ).toContain("list: () => guardEnvelope(api.get('/log/list'))")
    expect(API_TS, 'sdk get 返回 ApiResponse').toContain('get<T>(path: string, options?: ApiRequestOptions): Promise<ApiResponse<T>>')
    expect(ROUTES_RS, '唯一注册').toContain('.route("/log/list", get(log_list))')
    // t272（C4 管理面授权）给这个只读端点加了会话 + 管理员门，签名从单行
    // `log_list(pool: Extension<Pool>)` 变成多行带 session 参数的形态。
    // 这里断言「行为契约」而不是「签名怎么写」：handler 存在、且确实过了
    // require_session + u2_require_admin 两道门——否则前端日志页在无权限
    // 时仍会拿到全量审计日志。
    expect(CMS_LIB, 'handler').toContain('pub async fn log_list(')
    expect(CMS_LIB, '会话必填').toContain('require_session(session)?')
    expect(CMS_LIB, '管理员门').toContain('u2_require_admin(&pool, &session).await?')
    expect(CMS_LIB, '查真表').toContain('list_from_table_filtered_legacy(&pool, "x_cms_log"')
    expect(CMS_LIB, 'SELECT * 全列').toContain('"SELECT * FROM {}{}{}"')
    expect(CMS_LIB, 'row_to_json 全列序列化').toContain('rows.iter().map(row_to_json).collect()')
    expect(MIGRATION, '真表').toContain('CREATE TABLE IF NOT EXISTS x_cms_log')
    expect(RESPONSE_RS, 'ActionResult 信封').toContain('pub struct ActionResult<T>')
    expect(RESPONSE_RS, '信封 data 字段').toContain('pub data: Option<T>')
  })

  // t669：原第 ② 条「解包修复锚点」（源码正则）已删除：
  // 第 ④ 条用严格双信封真挂载断言六列进 DOM —— 若恢复旧的单层解包，表格会当场消失而变红，
  // 因此源码锚点是被完全覆盖的冗余断言，删除不降低强度。

  it('3 mock 严格双信封 + x_cms_log 十真列，禁塞端点外字段自证', () => {
    expect(Object.keys(REAL_ROW).sort()).toEqual(['app_id','category_id','create_time','doc_id','id','ip_address','operation_detail','operation_level','operation_type','person_id'])
    for (const fake of ['title', 'processName', 'applicationName', 'creator', 'createTime', 'email']) {
      expect(REAL_ROW, '端点无此字段，禁塞入 mock 自证：' + fake).not.toHaveProperty(fake)
    }
    expect(listRows).toEqual([REAL_ROW])
  })

  it('4 运行时真渲染：六真列进 DOM + 零 POST（决定性活断言，软化后旧解包恢复全绿）', async () => {
    const { host, app } = await mountViewer()
    expect(calls.some((c) => c.verb === 'get' && c.path === LIST_EP), '未调真实日志端点').toBe(true)
    expect(calls.filter((c) => c.verb === 'post').length, '日志加载禁止 POST').toBe(0)
    const page = host.querySelector('[data-testid="log-viewer-page"]')
    expect(page, '页面未渲染').not.toBeNull()
    // t669：原第 ⑥ 条的三个分区从源码文本改为真实 DOM。
    for (const label of ['页面标题与刷新', '日志筛选', '日志结果']) {
      expect(host.querySelector(`[aria-label="${label}"]`), 'R23 分区缺失：' + label).not.toBeNull()
    }
    const table = host.querySelector('table.data-table')
    expect(table, '数据表未渲染（日志页仍恒空）').not.toBeNull()
    const text = page?.textContent ?? ''
    for (const value of [REAL_ROW.app_id, REAL_ROW.operation_type, REAL_ROW.operation_level, REAL_ROW.person_id, REAL_ROW.ip_address, REAL_ROW.operation_detail]) {
      expect(text, '真实列未渲染：' + value).toContain(value)
    }
    app.unmount(); host.remove()
  })

  it('5 空数组空态：双信封 data=[] 时显示空态而非破折号表格', async () => {
    listRows = []
    const { host, app } = await mountViewer()
    const text = host.textContent ?? ''
    expect(text, '空态文案缺失').toContain('暂无日志')
    expect(host.querySelector('table.data-table'), '空数据不应渲染表格').toBeNull()
    app.unmount(); host.remove()
  })

  // t669：三分区与六列已在挂载 DOM 上断言（第 ④ 条）；四态链现在由真实状态覆盖
  // （⑦ loading、⑧ error、第 ⑤ empty、第 ④ data）。这里只剩「禁按位置拆字段」。
  it('6 R23 守卫：禁 split / parts[n] 位置取值', () => {
    const text = src()
    expect(text).not.toMatch(/\.split\(/)
    expect(text).not.toMatch(/parts\[\d+\]/)
  })

  it('7 加载态：查询未完成时渲染骨架，不渲染表格与空态', async () => {
    mode = 'loading'
    const { host, app } = await mountViewer()
    expect(host.querySelector('.loading-state'), '加载骨架缺失').not.toBeNull()
    expect(host.querySelector('table.data-table')).toBeNull()
    expect(host.textContent ?? '', '加载中不得显示空态').not.toContain('暂无日志')
    app.unmount(); host.remove()
  })

  it('8 错误态：日志端点失败时渲染错误分支（role=alert），不渲染表格', async () => {
    mode = 'error'
    const { host, app } = await mountViewer()
    expect(host.querySelector('[role="alert"]'), '错误态未渲染').not.toBeNull()
    expect(host.querySelector('table.data-table'), '错误态不应渲染表格').toBeNull()
    app.unmount(); host.remove()
  })
})
