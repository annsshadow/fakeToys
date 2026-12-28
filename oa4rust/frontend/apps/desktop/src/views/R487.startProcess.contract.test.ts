// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R44/R487 发起流程入口契约：/approval/start 真页面（非 redirect）+ 导航项 +
 * 门面五方法命中已注册路由 + 视图四态/防重入/失败原文 + 我发起的空态真入口。
 *
 * t678（行为化，按 note 090）：
 *  - it1：真实 router.resolve('/approval/start') 断言组件非 redirect 壳；NAV 直接 import 运行时数据断言成员；
 *         StartedWorkView 真挂载空态断言「去发起流程」按钮与点击跳转。
 *  - it2：门面五方法 API 面（typeof === 'function'）+ 对 mock api 的真调用断言端点/动词/编码/body；
 *         顶层键 processStart 用运行时对象断言。
 *  - it3/it4 由 t679/t683 负责，本单不动。
 *  - 保留的源码文本断言（it1 的 :44-46 视图文本质量、it3/it4）注明覆盖者/理由见 note 090 配套实现 note。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'StartProcessView.vue')
const STARTED = readFileSync(resolve(VDIR, 'StartedWorkView.vue'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const src = () => readFileSync(VIEW, 'utf8')

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  resolved: null as any,
  pushCalls: [] as string[],
}))

// main.ts 有副作用不可整体执行：mock createRouter 捕获真实路由表，立刻用真实 createRouter+createMemoryHistory
// resolve('/approval/start') 并抛哨兵中断 main.ts 后续副作用；断言只看 resolve 的真实结果。
vi.mock('vue-router', async (importOriginal) => {
  const actual = await importOriginal<typeof import('vue-router')>()
  return {
    ...actual,
    createRouter: (opts: any) => {
      const probe = actual.createRouter({ history: actual.createMemoryHistory(), routes: opts.routes })
      H.resolved = probe.resolve('/approval/start')
      throw new Error('__ROUTES_CAPTURED__')
    },
    useRouter: () => ({ push: (to: string) => { H.pushCalls.push(to); return Promise.resolve() } }),
  }
})

vi.mock('@oa4rust/sdk', () => ({
  api: {
    setBase: () => {},
    get: (p: string) => { H.calls.push({ verb: 'get', path: p }); return Promise.resolve({ data: {} }) },
    post: (p: string, b?: unknown) => { H.calls.push({ verb: 'post', path: p, body: b }); return Promise.resolve({ data: {} }) },
    put: (p: string, b?: unknown) => { H.calls.push({ verb: 'put', path: p, body: b }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { H.calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
    upload: (p: string) => { H.calls.push({ verb: 'upload', path: p }); return Promise.resolve({ data: {} }) },
  },
  setWebSocketBase: () => {},
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  extractErrorMessage: (r: any) => String(r?.message ?? r?.data?.message ?? ''),
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: null } }),
  createThemeProvider: () => ({ init: () => {} }),
}))

vi.mock('@tanstack/vue-query', async () => {
  const { ref: vueRef } = await import('vue')
  return {
    QueryClient: class QueryClient { constructor(_o?: unknown) {} },
    VueQueryPlugin: {},
    useQuery: (opts: any) => {
      const data = vueRef(null as unknown)
      const error = vueRef(null as unknown)
      const isLoading = vueRef(false)
      const isError = vueRef(false)
      Promise.resolve(opts.queryFn()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e; isError.value = true })
      return { data, error, isLoading, isError, refetch: () => {} }
    },
    useQueryClient: () => ({ invalidateQueries: () => {} }),
  }
})

vi.mock('@oa4rust/ui', async () => {
  const { h: hFn } = await import('vue')
  const passthrough = () => ({ setup: (_p: any, { slots }: any) => () => hFn('div', {}, slots.default?.()) })
  return {
    PageHeader: passthrough(),
    NoticeBar: passthrough(),
    AsyncState: passthrough(),
    EmptyState: {
      props: ['title', 'description', 'actionLabel'],
      setup: (p: any, { emit }: any) => () => hFn('button', { 'data-testid': 'go-start', onClick: () => emit('action') }, p.actionLabel),
    },
    ConfirmDialog: passthrough(),
    OrganizationSelector: passthrough(),
  }
})

beforeEach(() => { H.calls.length = 0; H.pushCalls.length = 0; H.resolved = null })

describe('R44/R487 发起流程：路由 + 导航 + 门面 + 视图四态 + 我发起的空态入口', () => {
  it('1 /approval/start 真组件非 redirect（真实 router.resolve）+ NAV 运行时数据 + 空态真入口点击跳转', async () => {
    // (a) 真实 router.resolve：import main.ts 触发 createRouter mock 捕获路由表并 resolve。
    let captured = false
    try {
      await import('../main')
    } catch (e: any) {
      captured = e?.message === '__ROUTES_CAPTURED__'
    }
    expect(captured, 'main.ts 的 createRouter 应被捕获').toBe(true)
    const r = H.resolved
    expect(r, 'resolve 结果缺失').toBeTruthy()
    expect(r.name, '发起流程路由名').toBe('StartProcessView')
    const leaf = r.matched[r.matched.length - 1]
    expect(leaf.redirect, '发起流程不得是 redirect 空壳').toBeUndefined()
    expect(typeof (leaf.components as any)?.default, '发起流程须为懒加载组件').toBe('function')

    // (b) NAV 运行时数据（不是源码文本）。
    const nav = await import('../../../../packages/ui/src/components/pcPrimaryNav')
    expect(nav.TARGET_IA_ROUTES, 'TARGET_IA_ROUTES 缺 /approval/start').toContain('/approval/start')
    const group = nav.pcPrimaryNavGroups.find((g) => g.items.some((i) => i.path === '/approval/start'))
    expect(group?.items.find((i) => i.path === '/approval/start'), '导航分组缺发起流程项').toMatchObject({ label: '发起流程', icon: 'check-square' })

    // (c) StartedWorkView 真挂载空态：按钮存在、文案正确、点击真跳 /approval/start。
    const { default: View } = await import('./StartedWorkView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
    app.mount(host)
    for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
    const btn = host.querySelector('[data-testid="go-start"]') as HTMLButtonElement | null
    expect(btn, '空态未渲染「去发起流程」按钮').not.toBeNull()
    expect(btn?.textContent, '空态按钮文案').toContain('去发起流程')
    btn?.click()
    await nextTick()
    expect(H.pushCalls, '空态点击应跳 /approval/start').toContain('/approval/start')
    app.unmount()
    host.remove()

    // (d) 保留的源码文本断言（理由：视图文本质量守卫，非路由/门面 API 面，未被上面的行为断言覆盖）。
    expect(STARTED, '当前节点列未走可读兜底').toContain('displayNodeName(')
    expect(STARTED, '页头说明未改诚实口径').toContain('数据源只提供活动标识')
  })

  it('2 门面五方法为可调用 API，端点/动词/编码/body 经真调用断言，顶层键运行时已注册', async () => {
    const facade: any = await import(FACADE)
    const svc = facade.processStartService
    for (const m of ['startableProcesses', 'getProcessDefinition', 'getFormDefinition', 'startWork', 'saveWorkData'])
      expect(typeof svc[m], '门面方法必须是可调用函数: ' + m).toBe('function')
    const { apis } = await import('../../../../packages/apis/src/index')
    expect((apis as any).processStart, '顶层 processStart 键须注册到 apis').toBe(svc)
    await svc.startableProcesses()
    await svc.getProcessDefinition('p 1')
    await svc.getFormDefinition('f/1')
    const request = { approver: 'reviewer', formData: { reason: '申请' }, idempotencyKey: 'request-1' }
    await svc.startWork('p-1', '标题', request)
    await svc.saveWorkData('w-1', { a: 'b' })
    expect(H.calls, '端点/动词/编码/body 必须真发到 mock api').toEqual([
      { verb: 'get', path: '/processplatform/service/processing/startable' },
      { verb: 'get', path: '/processplatform/assemble/designer/get/p%201' },
      { verb: 'get', path: '/form/f%2F1' },
      { verb: 'post', path: '/processplatform/service/processing/work', body: { process: 'p-1', title: '标题', ...request } },
      { verb: 'put', path: '/processplatform/service/processing/data/work/w-1', body: { a: 'b' } },
    ])
  })

  it('3 视图经门面取数与提交，无 api 直连；startWork 在 saveWorkData 之前', () => {
    const text = src()
    expect(text, '视图直连 api').not.toMatch(/\bapi\.(get|post|put|delete|patch)\(/)
    expect(text).toContain('processStartService.startableProcesses(')
    expect(text).not.toContain('processStartService.getProcessDefinition(')
    expect(text).toContain('processStartService.approvers(')
    expect(text).toContain('processStartService.getFormDefinition(')
    expect(text).toContain('processStartService.startWork(')
    expect(text).toContain('processStartService.saveWorkData(')
    expect(text.indexOf('.startWork('), 'startWork 必须先于 saveWorkData').toBeLessThan(text.indexOf('.saveWorkData('))
    expect(text, '成功跳转我发起的').toContain("router.push('/approval/started')")
    expect(text, '复用统一表单渲染器').toContain('<XformRuntime')
    expect(text, 't581: prop 级注入证明裸标签断言不够').toContain(':errors="errors"')
    expect(text, '表单值未双向绑定').toContain('v-model="values"')
    expect(text, '附件上传未走门面').toContain('contentCenterService.uploadFile(')
    expect(text, '附件落点未明示根目录').toContain('根目录')
  })

  it('4 四态齐全（loading/error/empty/list）+ error role=alert 可重试 + busy 防重入 + 失败原文', () => {
    const text = src()
    // t679：role=status / role=alert / 空态文案 / 重试 四条已改为行为断言
    // （R487.startProcess.behavior.test.ts）；busy 与失败原文尚未转换。
    expect(text, '缺 busy 防重入').toContain('if (submitting.value) return')
    expect(text, '按钮未禁用').toContain(':disabled="submitting"')
    expect(text, '失败未保留后端原文').toContain("describeFailure('发起失败', error)")
    expect(text, '校验错误未提示').toContain('validateFormValues(')
  })
})
