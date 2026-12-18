// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R47b 诚实降级回归：真实分页端点 6 字段必须经 facade 进 DOM；端点不返回字段显示 — + 说明。
 * 运行期 jsdom + vi.mock + createApp；旧自证断言（塞端点外字段）与空洞注入都必须转红。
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
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const V = resolve(import.meta.dirname, './WorkbenchTodo.vue')
const F = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const src = readFileSync(V, 'utf8')
const facade = readFileSync(F, 'utf8')

const TODO_PATH = '/processplatform/assemble/surface/task/list/my/paging/1/size/20'
// R47b：mock 必须对齐真实分页端点 6 字段形状（id/work/title/processName/taskStatus/createTime）。
// 禁止塞入端点不返回的 applicationName/expireTime/activityName（R41/R43 mock 自证根因）。
const REAL_TODOS = [
  {
    id: 'todo-1',
    work: 'work-1',
    title: 'R47-真实标题-待办任务',
    processName: '费用报销工作流',
    taskStatus: 'processing',
    createTime: '2026-12-02 09:00',
  },
]
let todoResponse: unknown[] = REAL_TODOS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      calls.push({ verb: 'get', path })
      if (path === TODO_PATH) return { data: { data: todoResponse } }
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

async function mountTodo() {
  const { default: View } = await import('./WorkbenchTodo.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }

describe('R47 待办字段吞噬回归：真字段进 DOM + 空洞注入转红', () => {
  beforeEach(() => { calls.length = 0; todoResponse = REAL_TODOS })

  it('①门面 getMyTodos 仍是原端点原动词，顶层 Object.assign 五键零破', () => {
    expect(facade).toMatch(/getMyTodos:\s*\(\s*page:\s*number,\s*size:\s*number\s*\)\s*=>/)
    expect(facade, 'getMyTodos 原端点/动词被改').toMatch(/api\.get\(`\$\{SURFACE\}\/task\/list\/my\/paging\/\$\{page\}\/size\/\$\{size\}`\)/)
    expect([...facade.matchAll(/Object\.assign\(apis,/g)].length).toBe(1)
    for (const key of ['workbench: workbenchService', 'approval: approvalTaskService', 'org: orgPersonService', 'content: contentCenterService']) {
    // t384 删除了 systemAdminService（deadWrappersRemoved.contract.test.ts 钉住它 undefined）：
    // 这里同步为「不存在」，其余四键断言强度不变。
    expect(facade, 'systemAdminService 已被 t384 删除').not.toContain('systemAdmin: systemAdminService')
      expect(facade, '顶层键被改 ' + key).toContain(key)
    }
  })

  it('②字段按名渲染，禁 .split/parts[n]/[0]/[1] 位置拆分', () => {
    for (const field of ['row.title', 'row.source', 'row.dueTime', 'row.status', 'row.createTime']) {
      expect(src, '缺按名字段 ' + field).toContain(field)
    }
    for (const bad of ['.split(', '.parts[', '[0]', '[1]']) expect(src, '禁位置拆分 ' + bad).not.toContain(bad)
  })

  it('③运行时真渲染：真实分页 6 字段进 DOM，截止列诚实 — + 数据限制说明（旧自证断言/空洞注入必红）', async () => {
    const { host, app } = await mountTodo()
    await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === TODO_PATH), '未调待办真端点').toBe(true)
    const row = host.querySelector('[data-testid="workbench-todo-row"]')
    expect(row, '待办行未渲染').not.toBeNull()
    const text = row?.textContent ?? ''
    // 真实 4 列（标题/流程/状态/时间）按名进 DOM，非 — 占位、非伪造
    for (const value of [REAL_TODOS[0].title, REAL_TODOS[0].processName, REAL_TODOS[0].createTime]) {
      expect(text, '真实字段未渲染：' + value).toContain(value)
    }
    // t27：taskStatus 原值以 data-* 承载可机器核验（防写死常量），文本走 StatusTag 中文标签
    expect(row?.getAttribute('data-task-status'), '原值必须可达且非伪造').toBe(REAL_TODOS[0].taskStatus)
    expect(text, '界面必须中文化').toContain('处理中')
    // 端点不提供截止时间：诚实降级 —，不得伪造
    expect(text, '截止时间必须诚实显示 —').toContain('截止：—')
    // 数据限制说明在页面上，证明 — 是降级而非 bug
    const note = host.querySelector('[data-testid="todo-data-note"]')
    expect(note, '数据限制说明缺失').not.toBeNull()
    expect(note?.textContent ?? '', '说明必须点明数据源限制').toMatch(/数据源.*不提供/)
    app.unmount()
    host.remove()
  })
})
