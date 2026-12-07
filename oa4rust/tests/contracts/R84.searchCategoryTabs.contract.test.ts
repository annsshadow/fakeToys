// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R84（t313）PC 全局搜索分类 tab 恒空错配修复契约（行为级活断言）。
 * 根因：SearchApp.vue:35/:44/:53 按 x.type==='doc'/'process'/'org' 过滤，
 * 但 :94-97 doSearch 只 map 出 type:'design'/'view'，三字面量全库零生产者
 * → 文档/流程/组织三个 tab 永远 0 条（交互断层·功能级）。
 * 修法：仅 template 把三分栏改为「查询设计/查询视图」两类对应真实 design/view
 * 维度，副标题同步；script/style/后端零改；禁造假补三个假分类（R16c）。
 * 三点实证：前端消费点 + lib.rs:617 POST 真注册 + u2_closures.rs:656-662
 * 仅返回 designList/viewList 两维度；rbac.rs:332 Public 无降级。
 * mock 严格后端真信封字段禁端点外字段自证（R41-F1/R43-F1），真挂载断言
 * 分类 tab 与真实列表一一对应、旧三假 tab 消失。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

// 双向反证开关：默认 true 保持硬断言；反证临时改 false 证明确为拦点。
const STRICT = true

const CDIR = import.meta.dirname
const VIEW = resolve(CDIR, '../../frontend/apps/desktop/src/views/SearchApp.vue')
const GUARD = resolve(CDIR, '../../frontend/apps/desktop/src/views/SearchApp.business.contract.test.ts')
const ROUTES = resolve(CDIR, '../../backend/crates/query_assemble_surface/src/lib.rs')
const HANDLER_FILE = resolve(CDIR, '../../backend/crates/query_assemble_surface/src/u2_closures.rs')
const RBAC = resolve(CDIR, '../../backend/crates/shared/src/middleware/rbac.rs')
const read = (p: string): string => readFileSync(p, 'utf8')

const source = read(VIEW)
const TEMPLATE = source.slice(source.indexOf('<template>'), source.indexOf('</template>'))
const SCRIPT = source.slice(source.indexOf('<script setup'), source.indexOf('</script>'))
const STYLE = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
const backendRoutes = read(ROUTES)
const backendHandler = read(HANDLER_FILE)
const backendRbac = read(RBAC)

// 后端真实信封（response.rs ActionResult::success + search_post 两维度）。
// design 行真字段 id/name/category（u2_closures.rs:622-632）；
// view 行真字段 id/name/viewFlag（u2_closures.rs:639-652），禁塞 category 自证。
const DESIGN_ROW = { id: 'd84-1', name: '预算审批查询设计', category: '审批' }
const VIEW_ROW = { id: 'v84-1', name: '合同台账查询视图', viewFlag: 'flag84' }
const RESPONSE = {
  success: true,
  data: { key: '预算', designList: [DESIGN_ROW], viewList: [VIEW_ROW] },
  type: 'success',
  message: '',
  count: 0,
  size: 0,
  position: 0,
}

const calls: Array<{ method: string; path: string; body: unknown }> = []
const postImpl = (path: string, body: unknown) => {
  calls.push({ method: 'POST', path, body })
  return Promise.resolve(RESPONSE)
}

vi.mock('@oa4rust/sdk', () => ({
  api: { post: (path: string, body: unknown) => postImpl(path, body) },
  isRequestCancelled: () => false,
  ApiError: class ApiError extends Error {},
}))

beforeEach(() => { calls.length = 0 })

async function mountView(query: string) {
  const { default: View } = await import('../../frontend/apps/desktop/src/views/SearchApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 30; i++) { await Promise.resolve(); await nextTick() }
  const input = host.querySelector('input[type=search]') as HTMLInputElement | null
  expect(input, '搜索框未渲染').not.toBeNull()
  input!.value = query
  input!.dispatchEvent(new Event('input', { bubbles: true }))
  await nextTick()
  const form = host.querySelector('form[data-testid=search-form]') as HTMLFormElement | null
  expect(form, '搜索表单未渲染').not.toBeNull()
  form!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function tabLabels(host: HTMLElement): string[] {
  return Array.from(host.querySelectorAll('[role="tab"]')).map((e) => (e.textContent ?? '').trim())
}
function detailsByLabel(host: HTMLElement, label: string): HTMLElement {
  const found = Array.from(host.querySelectorAll('details')).find((d) => {
    const s = d.querySelector('[role="tab"]')
    return !!s && (s.textContent ?? '').trim() === label
  })
  expect(found, '未找到分类 tab：' + label).toBeTruthy()
  return found as HTMLElement
}
function rowTitles(details: HTMLElement): string[] {
  return Array.from(details.querySelectorAll('.ri-title')).map((e) => (e.textContent ?? '').trim())
}

describe('R84 PC 全局搜索分类 tab 恒空错配修复（jsdom 行为级活断言）', () => {
  it('1 三点实证：后端 POST 真注册 + 仅 design/view 两维度 + 前端 script 零改', () => {
    expect(backendRoutes, 'queryview/search POST 真注册').toContain('.route("/api/queryview/search", post(u2::search_post))')
    expect(backendHandler, 'handler 返 designList').toContain('"designList".to_string()')
    expect(backendHandler, 'handler 返 viewList').toContain('"viewList".to_string()')
    expect(backendHandler, '后端无 doc 假维度').not.toContain('"docList".to_string()')
    expect(backendRbac, 'Public 无鉴权降级').toContain('register_prefix("/api/queryview/search", PermissionLevel::Public)')
    expect(SCRIPT, '端点未改').toContain("api.post('/api/queryview/search'")
    expect(SCRIPT, 'design type 未改').toContain("type: 'design'")
    expect(SCRIPT, 'view type 未改').toContain("type: 'view'")
    expect(SCRIPT, '取消器未改').toContain('searchRun.run(')
    if (STRICT) {
      expect(TEMPLATE, 'doc 假分类必须消失').not.toMatch(/x\.type==='doc'/)
      expect(TEMPLATE, 'process 假分类必须消失').not.toMatch(/x\.type==='process'/)
      expect(TEMPLATE, 'org 假分类必须消失').not.toMatch(/x\.type==='org'/)
    }
  })

  it('2 mock 严格后端真信封形状，禁塞端点外字段自证', () => {
    expect(Object.keys(RESPONSE.data).sort()).toEqual(['designList', 'key', 'viewList'])
    expect(Object.keys(DESIGN_ROW).sort()).toEqual(['category', 'id', 'name'])
    expect(Object.keys(VIEW_ROW).sort()).toEqual(['id', 'name', 'viewFlag'])
    for (const fake of ['docList', 'processList', 'orgList', 'type']) {
      expect(RESPONSE.data, '禁塞端点外字段自证：' + fake).not.toHaveProperty(fake)
    }
    expect(VIEW_ROW, 'view 行不得塞 category 自证').not.toHaveProperty('category')
    expect(backendHandler, 'design 行真字段 category').toContain('"category".to_string()')
    expect(backendHandler, 'view 行真字段 viewFlag').toContain('"viewFlag".to_string()')
  })

  it('3 副标题与真实维度同步', () => {
    if (STRICT) {
      expect(TEMPLATE, '副标题须同步真实维度').toContain('跨查询设计与查询视图的统一检索')
      expect(TEMPLATE, '旧假分类副标题必须消失').not.toContain('跨文档、流程与组织的统一检索')
    }
  })

  it('4 jsdom 决定性活断言：分类 tab 仅 design/view 两类，真展示对应列表，无 doc/process/org 假 tab', async () => {
    const { host, app } = await mountView('预算')
    expect(calls.some((c) => c.method === 'POST' && c.path === '/api/queryview/search'), '未命中真实搜索端点').toBe(true)
    expect((calls[0]?.body as any)?.key, '请求键须为关键词').toBe('预算')
    const tabs = tabLabels(host)
    expect(tabs.length, 'role=tab 数应为全部+两类').toBe(3)
    if (STRICT) {
      expect(tabs, '分类 tab 标签须与后端两维度一一对应').toEqual(['全部结果', '查询设计', '查询视图'])
      expect(tabs).not.toContain('文档')
      expect(tabs).not.toContain('流程')
      expect(tabs).not.toContain('组织')
      expect(rowTitles(detailsByLabel(host, '查询设计')), '查询设计 tab 须只展示 design 真实行').toEqual(['预算审批查询设计'])
      expect(rowTitles(detailsByLabel(host, '查询视图')), '查询视图 tab 须只展示 view 真实行').toEqual(['合同台账查询视图'])
      expect(host.textContent ?? '', '真实 design 名须进 DOM').toContain('预算审批查询设计')
      expect(host.textContent ?? '', '真实 view 名须进 DOM').toContain('合同台账查询视图')
    }
    app.unmount(); host.remove()
  })

  it('5 SearchApp.business 守卫最小同步：新标签在、结构锚点未删', () => {
    const guard = read(GUARD)
    expect(guard, '守卫不得删 tablist 锚点').toContain('role="tablist"')
    expect(guard, '守卫不得删 v-for 锚点').toContain('v-for="r in results"')
    expect(guard, '守卫不得 it.skip').not.toContain('it.skip')
    if (STRICT) {
      expect(guard, '守卫须同步查询设计').toContain('查询设计')
      expect(guard, '守卫须同步查询视图').toContain('查询视图')
      expect(guard, '守卫不得再锁文档假分类').not.toContain("toContain('文档')")
      expect(guard, '守卫不得再锁流程假分类').not.toContain("toContain('流程')")
      expect(guard, '守卫不得再锁组织假分类').not.toContain("toContain('组织')")
    }
  })

  it('6 三点实证适用（非 N/A）：本轮为前端分类维度与后端返回维度错配修复', () => {
    expect(backendRoutes.length).toBeGreaterThan(0)
    expect(source.length).toBeGreaterThan(2000)
  })
})
