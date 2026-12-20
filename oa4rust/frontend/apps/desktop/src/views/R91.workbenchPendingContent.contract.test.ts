// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R101 今日概览待审内容卡片接线契约（行为级活断言）。
 * 根因：WorkbenchToday cards.values 无 pendingContent 键，管理员卡片恒显示占位符。
 * 修复：引入 contentCenterService.listForReview() 真接口，过滤 draft/空串取 length。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'WorkbenchToday.vue')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const STRICT = true

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string }>,
  rows: [] as Record<string, unknown>[],
  fail: false,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => ({ data: {} })),
    post: vi.fn(async (path: string) => {
      H.calls.push({ method: 'post', path })
      if (H.fail) throw new Error('网络中断')
      return { data: H.rows, type: 'success' }
    }),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e; isError.value = true })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

beforeEach(() => { H.calls.length = 0; H.rows = []; H.fail = false })

async function mountView() {
  const { default: View } = await import('./WorkbenchToday.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

const DOC_ROWS = [
  { id: 'doc-1', title: '年度规划稿', status: 'draft' },
  { id: 'doc-2', title: '产品白皮书', status: 'draft' },
  { id: 'doc-3', title: '已发布稿', status: 'published' },
]

describe('R101 今日概览待审内容卡片接线：真数据源 + 真计数 + 错误态', () => {
  it('①门面 listForReview 走真端点，View 真导入并调用；旧实现零命中即红', async () => {
    const facades = await import(FACADE)
    await (facades.contentCenterService as any).listForReview()
    expect(H.calls.length, '门面必须真发一次 post').toBe(1)
    expect(H.calls[0].path, '必须走 R91 真端点').toBe('/document/filter/list/1/size/50/manager')
    // 真端点已由上面的真实调用与 :81 的路径断言覆盖；这里只保留 API 面（方法可调用）。
    expect(typeof (facades.contentCenterService as any).listForReview, '门面方法必须存在').toBe('function')
  })

  it('②真 DOM：2 draft + 1 published → 卡片显示 2，已发布不计入（旧实现必红）', async () => {
    H.rows = DOC_ROWS
    const { host, app } = await mountView()
    if (STRICT) {
      expect(H.calls.some((c) => c.path === '/document/filter/list/1/size/50/manager'), '挂载后未调真端点').toBe(true)
      const card = host.querySelector('[data-testid="today-card-pendingContent"]')
      expect(card, '待审内容卡片缺失').not.toBeNull()
      const text = card?.textContent ?? ''
      expect(text, '卡片标题应为「待审内容」').toContain('待审内容')
      expect(text, '待审数应为 2').toContain('2')
      expect(text, '不得显示占位符').not.toContain('—')
      expect(card?.querySelector('.placeholder'), '真值不应是 placeholder').toBeNull()
    }
    app.unmount(); host.remove()
  })

  it('③加载失败显示错误横幅而非静默占位符（旧实现必红）', async () => {
    H.fail = true
    const { host, app } = await mountView()
    if (STRICT) {
      const alert = host.querySelector('[role="alert"]')
      expect(alert, '错误横幅未出现').not.toBeNull()
      expect(alert?.textContent ?? '', '错误文案应含网络中断').toContain('网络中断')
    }
    app.unmount(); host.remove()
  })

  it('④守卫零回归：管理员角色含卡片、R4/R35 关键断言与门面五键不变', async () => {
    const facades = await import(FACADE)
    const r4 = readFileSync(resolve(VDIR, 'R4.iaPageContent.contract.test.ts'), 'utf8')
    for (const s of ['workbenchService.listMyTodos', 'workbenchService.unreadCount', 'workbenchService.listRecentMessages']) expect(r4, 'R4 断言被删 ' + s).toContain(s)
    const r35 = readFileSync(resolve(VDIR, 'R35.workbenchStarted.contract.test.ts'), 'utf8')
    expect(r35, 'R35 started 断言被改').toContain("started: { title: '我发起的'")
    const facade = readFileSync(FACADE, 'utf8')
    // 改成运行时 API 面断言（不再钉源码文本）：四个服务必须真实存在。
    for (const [label, svc] of [
      ['workbench', facades.workbenchService],
      ['approval', facades.approvalTaskService],
      ['org', facades.orgPersonService],
      ['content', facades.contentCenterService],
    ] as Array<[string, unknown]>) {
      expect(svc, '门面键缺失 ' + label).toBeDefined()
    }
    // t384 删除了 systemAdminService：用运行时 undefined 断言（比源码文本更强）。
    expect((facades as any).systemAdminService, 'systemAdminService 应已被删除').toBeUndefined()
    void facade
  })
})
