// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R88（t332）PC 系统运行概览日志摘要字段错配修复契约（行为级活断言）。
 * 根因：SystemOperationsView.vue:45-46 用 log.operation/log.createTime，
 * 但 /api/log/list 真返回 x_cms_log 列 operation_type/create_time，
 * 两个错配字段恒 undefined → 摘要恒破折号（功能级错配）。
 * 三点实证：domainFacades.ts:100 api.get('/api/log/list') + routes.rs:462
 * .route("/api/log/list", get(log_list)) + lib.rs:6116-6118 log_list 查
 * x_cms_log，lib.rs:345-346 SELECT * + row_to_json(:362) 保留真列名。
 * mock 后端真行只含真列 operation_type/create_time，禁塞 operation/createTime
 * 自证；jsdom 真挂载断言摘要显示真值而非破折号。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { ref } from 'vue'
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

// 双向反证开关：默认 true 保持硬断言；反证临时改 false 证明确为拦点。
const STRICT = true

const CDIR = import.meta.dirname
const VIEW = resolve(CDIR, './SystemOperationsView.vue')
const ROUTES = resolve(CDIR, '../../../../../backend/crates/cms_assemble_control/src/routes.rs')
const LIB = resolve(CDIR, '../../../../../backend/crates/cms_assemble_control/src/lib.rs')
const FACADE = resolve(CDIR, '../../../../packages/apis/src/domainFacades.ts')
const read = (p: string): string => readFileSync(p, 'utf8')

const source = read(VIEW)
const TEMPLATE = source.slice(source.indexOf('<template>'), source.indexOf('</template>'))
const backendRoutes = read(ROUTES)
const backendLib = read(LIB)
const facade = read(FACADE)

// 后端真行：x_cms_log 真列（lib.rs:11705 INSERT + R55 契约 REAL_ROW 旁证）。
// 严格禁塞前端旧错配字段 operation/createTime 自证。
const REAL_ROW: Record<string, unknown> = {
  id: 'r88-log-1',
  app_id: 'app88',
  operation_type: 'LOGIN',
  create_time: '2026-12-03 09:00:00',
  operation_level: 'INFO',
  person_id: 'p88',
  ip_address: '127.0.0.1',
  operation_detail: '用户登录',
}
const LOG_APP = 'app88'
const LOG_OP = 'LOGIN'
const LOG_TIME = '2026-12-03 09:00:00'

const calls: Array<{ verb: string; path: string }> = []
const listRows: any[] = [REAL_ROW]

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false }
    })
    return { data, error, isLoading, isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      calls.push({ verb: 'get', path: p })
      if (p === '/api/log/list') {
        return Promise.resolve({ success: true, data: { data: listRows, count: listRows.length, size: listRows.length, type: 'success', message: '', position: 0 } })
      }
      return Promise.resolve({ success: true, data: { data: [], count: 0, size: 0, type: 'success', message: '', position: 0 } })
    },
  },
  ApiError: class ApiError extends Error { status = 0 },
  isRequestCancelled: () => false,
}))

beforeEach(() => { calls.length = 0 })

async function mountView() {
  const { default: View } = await import('./SystemOperationsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function logItems(host: HTMLElement): HTMLElement[] {
  const section = host.querySelector('.soa-logs') as HTMLElement | null
  expect(section, '日志摘要区块未渲染').not.toBeNull()
  return Array.from(section!.querySelectorAll('li'))
}

describe('R88 系统运行概览日志摘要字段错配修复（jsdom 行为级活断言）', () => {
  it('1 三点实证：前端门面端点=后端真注册=SELECT真列', () => {
    expect(facade, '门面 GET /api/log/list').toContain("api.get('/api/log/list')")
    expect(backendRoutes, '后端真注册 GET').toContain('.route("/api/log/list", get(log_list))')
    expect(backendLib, 'handler 查 x_cms_log').toContain('list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[])')
    expect(backendLib, 'SELECT * 保留真列名').toContain('"SELECT * FROM {}{}"')
    expect(backendLib, 'row_to_json 保留真列键').toContain('rows.iter().map(row_to_json)')
    expect(backendLib, 'INSERT 真列 operation_type').toContain('operation_type')
    expect(backendLib, 'INSERT 真列 create_time').toContain('create_time')
    if (STRICT) {
      expect(TEMPLATE, '必须改用真列 operation_type').toContain('log.operation_type')
      expect(TEMPLATE, '必须改用真列 create_time').toContain('log.create_time')
      expect(TEMPLATE, '旧错配表达式 operation 必须消失').not.toContain('log.operation ??')
      expect(TEMPLATE, '旧错配字段 createTime 必须消失').not.toContain('log.createTime')
    }
  })

  it('2 mock 严格后端真行形状，禁塞前端错配字段自证', () => {
    expect(Object.keys(REAL_ROW).sort()).toEqual(['app_id', 'create_time', 'id', 'ip_address', 'operation_detail', 'operation_level', 'operation_type', 'person_id'])
    for (const fake of ['operation', 'createTime']) {
      expect(REAL_ROW, '禁塞错配字段自证：' + fake).not.toHaveProperty(fake)
    }
    expect(REAL_ROW.operation_type).toBe(LOG_OP)
    expect(REAL_ROW.create_time).toBe(LOG_TIME)
  })

  it('3 jsdom 真挂载：日志摘要显示 operation_type 操作真值，非破折号', async () => {
    const { host, app } = await mountView()
    const items = logItems(host)
    expect(items.length, '日志列表应有真行').toBeGreaterThan(0)
    const names = Array.from(host.querySelectorAll('.soa-logs .soa-name')).map((e) => (e.textContent ?? '').trim())
    expect(names, '操作列必须显示后端真值 LOGIN 而非破折号').toContain(LOG_OP)
    expect(names.join(''), '操作列不得恒破折号').not.toBe('—')
    app.unmount()
  })

  it('4 jsdom 真挂载：日志摘要显示 create_time 时间真值，非破折号', async () => {
    const { host, app } = await mountView()
    const metas = Array.from(host.querySelectorAll('.soa-logs .soa-meta')).map((e) => (e.textContent ?? '').trim())
    expect(metas, '时间列必须显示后端真值 create_time').toContain(LOG_TIME)
    expect(metas.join(''), '时间列不得恒破折号').not.toBe('—')
    expect(calls, '日志门面仅调 GET /api/log/list').toEqual(expect.arrayContaining([{ verb: 'get', path: '/api/log/list' }]))
    app.unmount()
  })
})
