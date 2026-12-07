// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R57（t210）CmsColumnApp CMS 栏目管理双信封解包修复契约。
 * 根因：sdk api.get<T>() 返回 ApiResponse<T>={success,data:T}；后端 ActionResult
 * 又包 {data:[rows],count,size,...}。旧 :122 Array.isArray(r?.data) 恒 false
 * （r.data 是 ActionResult 对象非数组）→ 返回 [] → 栏目页恒空，五列破折号
 * 是「数据没到」而非真缺字段。
 * 修法：双层解包，兼容单/双信封（r?.data?.data ?? r?.data ?? []）+ Array.isArray。
 * 三点实证：前端直连无 domainFacades；跨 crate 唯一注册 cms_core_entity/src/lib.rs:889-892
 * .route("/api/cms/core/entity/column/list", get(cms_entity_column_list))；
 * handler :458-462 → list_cms_entity_table(&pool,"x_cms_column",None,false)；
 * :409-413 SELECT id,name,parent_id AS parentId,sort_order AS sortOrder,description,
 * status,create_time::text AS createTime,update_time::text AS updateTime FROM x_cms_column；
 * :447 row_to_json 全列；:449-453 legacy_success 双信封。
 * mock 严格双信封 + x_cms_column 八真列，禁端点外字段自证（R47-F1）；
 * 运行时 jsdom 活断言五列真进 DOM、空数组空态、零 POST；旧单层解包必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'CmsColumnApp.vue')
const src = (): string => readFileSync(VIEW, 'utf8')
const CMS_LIB = readFileSync(resolve(VDIR, '../../../../../backend/crates/cms_core_entity/src/lib.rs'), 'utf8')
const SDK_API = readFileSync(resolve(VDIR, '../../../../packages/sdk/src/api.ts'), 'utf8')
const RESPONSE_RS = readFileSync(resolve(VDIR, '../../../../../backend/crates/shared/src/response.rs'), 'utf8')

// x_cms_column 八真列：cms_core_entity/src/lib.rs:410-412 SELECT ... AS camelCase。
const REAL_ROW = {
  id: 'col-r57-01',
  name: 'R57栏目真实名称',
  parentId: 'parent-r57-02',
  sortOrder: 37,
  description: 'R57 真实描述',
  status: 'active',
  createTime: '2026-12-03 08:00:00',
  updateTime: '2026-12-03 09:00:00',
}
const LIST_EP = '/api/cms/core/entity/column/list'
let listRows: any[] = [REAL_ROW]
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
  useMutation: () => ({ mutate: () => {}, isPending: ref(false) }),
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      calls.push({ verb: 'get', path: p })
      if (p === LIST_EP) {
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
// fmtTime 固定为原值回显，避免 Intl 区域格式差异影响「五列真值进 DOM」断言。
vi.mock('../utils/date', () => ({
  formatServerDateTime: (v: unknown) => String(v ?? ''),
}))
vi.mock('../utils/toast', () => ({
  toast: { error: () => {} },
  confirmMsg: async () => true,
}))
// vue ref 由下方真实导入（vi.mock 工厂不可直接引用外部变量）
import { ref } from 'vue'

beforeEach(() => { calls.length = 0; listRows = [REAL_ROW] })

async function mountView() {
  const { default: View } = await import('./CmsColumnApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

describe('R57 CmsColumnApp 双信封解包修复 + jsdom 活断言', () => {
  it('1 三点实证：前端直连 → 唯一注册 → 八真列全列序列化，双信封有据', () => {
    const text = src()
    expect(text, '必须门面直连、无 domainFacades 中间层').toContain('api.get(listEp)')
    expect(text, '端点字面量').toContain("const listEp = '/api/cms/core/entity/column/list'")
    expect(SDK_API, 'sdk get 返回 ApiResponse').toContain('get<T>(path: string, options?: ApiRequestOptions): Promise<ApiResponse<T>>')
    expect(CMS_LIB, '唯一注册端点').toContain('"/api/cms/core/entity/column/list",')
    expect(CMS_LIB, '唯一注册 handler').toContain('get(cms_entity_column_list)')
    expect(CMS_LIB, 'handler 定义').toContain('pub async fn cms_entity_column_list(')
    expect(CMS_LIB, 'handler 查真表').toContain('list_cms_entity_table(&pool, "x_cms_column", None, false)')
    expect(CMS_LIB, 'SELECT 八真列前段').toContain('SELECT id, name, parent_id AS parentId, sort_order AS sortOrder,')
    expect(CMS_LIB, 'SELECT 八真列后段').toContain('description, status, create_time::text AS createTime, update_time::text AS updateTime')
    expect(CMS_LIB, 'row_to_json 全列').toContain('rows.iter().map(shared::response::row_to_json).collect()')
    expect(CMS_LIB, 'legacy_success 双信封').toContain('Ok(Json(ActionResult::legacy_success(')
    expect(RESPONSE_RS, 'ActionResult 信封').toContain('pub struct ActionResult<T>')
    expect(RESPONSE_RS, '信封 data 字段').toContain('pub data: Option<T>')
  })

  it('2 解包锚点：双层 data 回退链 + Array.isArray 兜底（单层回退必红）', () => {
    const text = src()
    const start = text.indexOf('const r = (await api.get(listEp))')
    const end = text.indexOf('return rows', start)
    expect(start, '查询函数解包锚点缺失').toBeGreaterThanOrEqual(0)
    expect(end, 'return rows 锚点缺失').toBeGreaterThan(start)
    const block = text.slice(start, end)
    expect(block, '双层解包链 r?.data?.data ?? r?.data 缺失').toMatch(/\?\.data\s*\?\?\s*r\?\.data/)
    expect(block, 'Array.isArray 兜底缺失').toMatch(/Array\.isArray/)
    expect(block, '旧单层解包仍在').not.toMatch(/Array\.isArray\(r\?\.data\)\s*\?/)
  })

  it('3 mock 严格双信封 + x_cms_column 八真列，禁塞端点外字段自证', () => {
    expect(Object.keys(REAL_ROW).sort()).toEqual([
      'createTime', 'description', 'id', 'name', 'parentId', 'sortOrder', 'status', 'updateTime',
    ])
    for (const fake of ['title', 'viewId', 'xid', 'processName', 'applicationName', 'creator', 'email']) {
      expect(REAL_ROW, '端点无此字段，禁塞入 mock 自证：' + fake).not.toHaveProperty(fake)
    }
    expect(listRows).toEqual([REAL_ROW])
  })

  it('4 运行时真渲染：五列真值进 DOM + 零 POST（决定性活断言）', async () => {
    const { host, app } = await mountView()
    expect(calls.some((c) => c.verb === 'get' && c.path === LIST_EP), '未调真实栏目端点').toBe(true)
    expect(calls.filter((c) => c.verb === 'post').length, '栏目加载禁止 POST').toBe(0)
    const text = host.textContent ?? ''
    for (const value of [REAL_ROW.name, REAL_ROW.parentId, String(REAL_ROW.sortOrder), REAL_ROW.status, REAL_ROW.updateTime]) {
      expect(text, '真实列未渲染：' + value).toContain(value)
    }
    app.unmount(); host.remove()
  })

  it('5 空数组空态：双信封 data=[] 时显示空态而非破折号表格', async () => {
    listRows = []
    const { host, app } = await mountView()
    expect(calls.some((c) => c.verb === 'get' && c.path === LIST_EP), '空数组也须走真实端点').toBe(true)
    expect(host.textContent ?? '', '空态文案缺失').toContain('暂无数据')
    expect(host.querySelector('table.admin-table-grid'), '空数据不应渲染数据表格').toBeNull()
    app.unmount(); host.remove()
  })

  it('6 R298/R441 管理原语与端点能力零回归守卫', () => {
    const text = src()
    expect(text).toContain('<AdminPageHeader')
    expect(text).toContain('<AdminTable')
    expect(text).toContain('<AdminToolbar')
    expect(text).toContain('v-model="search"')
    expect(text).toContain('@search="loadData"')
    for (const ep of [LIST_EP, '/api/cms/core/entity/column/create', '/api/cms/core/entity/column/delete/']) {
      expect(text, '端点能力丢失：' + ep).toContain(ep)
    }
  })
})
