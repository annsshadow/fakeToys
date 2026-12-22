// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R46 已办字段吞噬回归：后端 SELECT 18 列真字段必须经 domainFacades.listDone 进 DOM。
 * 运行期 jsdom + vi.mock + createApp；空洞注入（删真实字段渲染）必红。
 */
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

const V = resolve(import.meta.dirname, './ApprovalDoneView.vue')
const F = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const src = readFileSync(V, 'utf8')
const facade = readFileSync(F, 'utf8')

const DONE_PATH = '/processplatform/assemble/surface/taskcompleted/list/my/paging/1/size/20'
const REAL_DONE = [
  {
    id: 'done-1',
    title: 'R46-真实标题-报销单',
    completedTime: '2026-11-30 16:20',
    creatorPerson: '张三',
    applicationName: '费用报销应用',
    processName: '报销审批流程',
    serial: 'BX-2026-1130',
    createTime: '2026-11-30 09:00',
    updateTime: '2026-11-30 16:20',
  },
]
let doneResponse: unknown[] = REAL_DONE
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      calls.push({ verb: 'get', path })
      if (path === DONE_PATH) return { data: { data: doneResponse } }
      return { data: [] }
    }),
    post: vi.fn(async (path: string) => { calls.push({ verb: 'post', path }); return { data: [] } }),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

async function mountDone() {
  const { default: View } = await import('./ApprovalDoneView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }

describe('R46 已办字段吞噬回归：真字段进 DOM + 空洞注入可转红', () => {
  beforeEach(() => { calls.length = 0; doneResponse = REAL_DONE })

  it('①门面 listDone 仍是原端点原动词，顶层 Object.assign 五键零破', () => {
    expect(facade).toMatch(/listDone:\s*\(\s*page\s*=\s*0,\s*size\s*=\s*20\s*\)\s*=>/)
    expect(facade, 'listDone 原端点/动词被改').toMatch(/api\.get\(`\$\{SURFACE\}\/taskcompleted\/list\/my\/paging\/\$\{page\}\/size\/\$\{size\}`\)/)
    expect([...facade.matchAll(/Object\.assign\(apis,/g)].length).toBe(1)
    for (const key of ['workbench: workbenchService', 'approval: approvalTaskService', 'org: orgPersonService', 'content: contentCenterService']) {
    // t384 删除了 systemAdminService（deadWrappersRemoved.contract.test.ts 钉住它 undefined）：
    // 这里同步为「不存在」，其余四键断言强度不变。
    expect(facade, 'systemAdminService 已被 t384 删除').not.toContain('systemAdmin: systemAdminService')
      expect(facade, '顶层键被改 ' + key).toContain(key)
    }
  })

  it('②字段按名渲染，禁 .split/parts[n]/[0]/[1] 位置拆分', () => {
    for (const field of ['row.title', 'row.completedTime', 'row.creatorPerson', 'row.applicationName', 'row.processName', 'row.serial', 'row.createTime']) {
      expect(src, '缺按名字段 ' + field).toContain(field)
    }
    for (const bad of ['.split(', '.parts[', '[0]', '[1]']) expect(src, '禁位置拆分 ' + bad).not.toContain(bad)
  })

  it('③运行时真渲染：listDone 真调 GET 且 SELECT 真字段进 DOM，非—占位（M1 空洞注入必红）', async () => {
    const { host, app } = await mountDone()
    await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === DONE_PATH), '未调已办真端点').toBe(true)
    const row = host.querySelector('[data-testid="approval-done-row"]')
    expect(row, '已办行未渲染').not.toBeNull()
    const text = row?.textContent ?? ''
    for (const value of [REAL_DONE[0].title, REAL_DONE[0].completedTime, REAL_DONE[0].creatorPerson, REAL_DONE[0].applicationName, REAL_DONE[0].processName, REAL_DONE[0].serial, REAL_DONE[0].createTime]) {
      expect(text, '真实字段未渲染：' + value).toContain(value)
    }
    expect(text, '结果列未兑现时保持诚实占位').toContain('—')

    // 排序必须消费 completedTime，而不是 createTime：同 createTime 不同 completedTime 可区分。
    doneResponse = [
      { id: 'done-old', title: '排序早', completedTime: '2026-11-29 10:00', createTime: '2026-11-30 09:00' },
      { id: 'done-new', title: '排序晚', completedTime: '2026-11-30 16:20', createTime: '2026-11-30 09:00' },
    ]
    const { host: sortHost, app: sortApp } = await mountDone()
    await flush()
    const titles = [...sortHost.querySelectorAll('[data-testid="approval-done-row"] .done-title')].map((n) => n.textContent ?? '')
    expect(titles[0], '默认倒序应按 completedTime 而非 createTime').toContain('排序晚')
    sortApp.unmount()
    sortHost.remove()

    app.unmount()
    host.remove()
  })
})
