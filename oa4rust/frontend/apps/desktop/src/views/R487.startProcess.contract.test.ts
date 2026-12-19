// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R44/R487 发起流程入口契约：/approval/start 真页面（非 redirect）+ 导航项 +
 * 门面五方法命中已注册路由 + 视图四态/防重入/失败原文 + 我发起的空态真入口。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'StartProcessView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const NAV = readFileSync(resolve(VDIR, '../../../../packages/ui/src/components/pcPrimaryNav.ts'), 'utf8')
const STARTED = readFileSync(resolve(VDIR, 'StartedWorkView.vue'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const src = () => readFileSync(VIEW, 'utf8')

const calls: Array<{ verb: string; path: string; body?: unknown }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => { calls.push({ verb: 'get', path: p }); return Promise.resolve({ data: {} }) },
    post: (p: string, b?: unknown) => { calls.push({ verb: 'post', path: p, body: b }); return Promise.resolve({ data: {} }) },
    put: (p: string, b?: unknown) => { calls.push({ verb: 'put', path: p, body: b }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
    upload: (p: string, _f: FormData) => { calls.push({ verb: 'upload', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0 })

describe('R44/R487 发起流程：路由 + 导航 + 门面 + 视图四态 + 我发起的空态入口', () => {
  it('1 main.ts 注册 /approval/start 真组件（非 redirect），导航分组与 TARGET_IA_ROUTES 同步', () => {
    expect(MAIN_TS, '发起流程路由未注册').toMatch(
      /path: '\/approval\/start',\s*name: 'StartProcessView',\s*component: \(\) => import\('\.\/views\/StartProcessView\.vue'\),\s*meta: \{ title: '发起流程' \}/,
    )
    expect(MAIN_TS, '发起流程不得 redirect 空壳').not.toMatch(/path: '\/approval\/start',\s*redirect:/)
    expect(NAV, 'TARGET_IA_ROUTES 缺 /approval/start').toContain("'/approval/start',")
    expect(NAV, '导航分组缺发起流程项').toContain("{ path: '/approval/start', label: '发起流程', icon: 'check-square' }")
    expect(STARTED, '我发起的空态未接真入口').toContain('action-label="去发起流程"')
    expect(STARTED, '我发起的空态动作未绑定').toContain('@action="goStart"')
    expect(STARTED, '空态动作未跳转发起流程').toContain("router.push('/approval/start')")
    expect(STARTED, '当前节点列仍直出机器 token').not.toContain('String(w.currentActivity ?? w.activity ?? w.currentNode ?? w.nodeName ?? "—")')
    expect(STARTED, '当前节点列未走可读兜底').toContain('displayNodeName(')
    expect(STARTED, '页头说明未改诚实口径').toContain('数据源只提供活动标识')
  })

  it('2 门面五方法命中已注册路由与动词，参数真编码、startWork/saveWorkData 真带 body', async () => {
    const fStart = FACADE_SRC.indexOf('export const processStartService')
    expect(fStart, 'processStartService 缺失').toBeGreaterThanOrEqual(0)
    const fBlock = FACADE_SRC.slice(fStart, FACADE_SRC.indexOf('\n}', fStart))
    for (const m of ['startableProcesses', 'getProcessDefinition', 'getFormDefinition', 'startWork', 'saveWorkData'])
      expect(fBlock, '门面方法缺失: ' + m).toContain(m + ':')
    expect(fBlock, '流程清单必须走已注册的 /list/{category} 模板路径').toContain('/processplatform/assemble/designer/list/')
    expect(fBlock, '流程清单分类必须编码').toContain('encodeURIComponent(category)')
    expect(FACADE_SRC, '顶层键 processStart 未追加').toContain('processStart: processStartService')
    expect([...FACADE_SRC.matchAll(/Object\.assign\(apis,/g)].length, '不得新增顶层 Object.assign').toBe(1)
    const facade = await import(FACADE)
    const svc = facade.processStartService as any
    await svc.startableProcesses()
    await svc.getProcessDefinition('p 1')
    await svc.getFormDefinition('f/1')
    await svc.startWork('p-1', '标题')
    await svc.saveWorkData('w-1', { a: 'b' })
    expect(calls).toEqual([
      { verb: 'get', path: '/processplatform/assemble/designer/list/all' },
      { verb: 'get', path: '/processplatform/assemble/designer/get/p%201' },
      { verb: 'get', path: '/form/f%2F1' },
      { verb: 'post', path: '/processplatform/service/processing/work', body: { process: 'p-1', title: '标题' } },
      { verb: 'put', path: '/processplatform/service/processing/data/work/w-1', body: { a: 'b' } },
    ])
  })

  it('3 视图经门面取数与提交，无 api 直连；startWork 在 saveWorkData 之前', () => {
    const text = src()
    expect(text, '视图直连 api').not.toMatch(/\bapi\.(get|post|put|delete|patch)\(/)
    expect(text).toContain('processStartService.startableProcesses(')
    expect(text).toContain('processStartService.getProcessDefinition(')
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
    expect(text).toContain('role="status"')
    expect(text).toContain('role="alert"')
    expect(text, '缺空态文案').toContain('暂无可发起的流程')
    expect(text, '缺重试').toContain('@click="reloadProcesses"')
    expect(text, '缺 busy 防重入').toContain('if (submitting.value) return')
    expect(text, '按钮未禁用').toContain(':disabled="submitting"')
    expect(text, '失败未保留后端原文').toContain("describeFailure('发起失败', error)")
    expect(text, '校验错误未提示').toContain('validateFormValues(')
  })
})
