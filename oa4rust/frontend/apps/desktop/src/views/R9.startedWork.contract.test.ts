// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R9 P2-03 我发起的审批契约：/app/approval/started 去 redirect 空壳。
 * 只做列表+当前节点+催办，不含他人待办/表单流转；数据全走 approvalTaskService。
 * R6/R7/R8 教训：筛选/催办必须真实消费响应式状态（非死控件）；契约行为级可失败。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'StartedWorkView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const PW = readFileSync(resolve(VDIR, 'ProcessWork.vue'), 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const calls: Array<{ verb: string; path: string; body?: unknown }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string, body?: unknown) => { calls.push({ verb: 'post', path, body }); return Promise.resolve({ data: {} }) },
    put: (path: string, body?: unknown) => { calls.push({ verb: 'put', path, body }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0 })

describe('R9 P2-03 我发起的审批视图：列表+当前节点+催办', () => {
  it('视图存在且三区块一页一职责，不含他人待办/表单流转控件', () => {
    expect(has(), '领域专属我发起视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="started-work-view"')
    expect(text, '列表区块').toContain('started-work-list')
    expect(text, '当前节点区块').toContain('started-work-node')
    expect(text, '催办区块').toContain('started-work-urge')
    expect(text, '不得渲染他人待办多选框').not.toMatch(/type="checkbox"/)
    expect(text, '不得含表单流转/审批动作').not.toMatch(/approveTask\(|rejectTask\(|saveFormData\(/)
  })

  it('数据走 approvalTaskService.listStarted 门面，无 api 字面端点', () => {
    const text = src()
    expect(text).toContain('approvalTaskService.listStarted(')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(text, '空态 role=alert').toMatch(/role="alert"/)
    expect(text, '无造假占位').toMatch(/暂无|—/)
    expect(text, '列表行标识').toContain('started-work-row')
  })

  it('筛选真实消费状态：keyword 经 onSearch 写入 appliedKeyword，再由 matchKw 谓词决定列表（非死控件）', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    expect(tpl, '筛选输入未绑定 keyword').toMatch(/v-model="keyword"/)
    const filterBody = text.match(/const filteredWorks = computed\(\(\) => \{[\s\S]*?\n  \}\)/)?.[0] ?? ''
    expect(filterBody, 'filteredWorks 未找到 computed 谓词体').not.toBe('')
    const returnExpr = filterBody.match(/return matchKw[^\n]*/)?.[0] ?? ''
    expect(returnExpr, '筛选词未进入过滤返回表达式').toContain('matchKw')
    expect(filterBody, 'matchKw 未由 appliedKeyword 参与').toMatch(/const matchKw = [^\n]*appliedKeyword\.value|const matchKw = [^\n]*keyword\.value/)
    expect(text, '筛选提交未写入 appliedKeyword').toMatch(/function onSearch\(\)(?::\s*void)?\s*\{[^}]*appliedKeyword\.value\s*=/s)
  })

  it('催办真实消费状态：点击行触发 urge 写入 urgeStatus，模板消费状态（非死按钮）', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    expect(tpl, '缺少催办点击入口').toMatch(/@click="urge\(/)
    expect(text, 'urge 未调用门面催办').toMatch(/async function urge[\s\S]*?approvalTaskService\.urgeTask\(/)
    expect(text, '催办状态未写入').toMatch(/function urge[\s\S]*?urgeStatus\.value\s*=/s)
    expect(tpl, '催办状态未在模板消费').toMatch(/v-(?:if|show)="[^"]*urgeStatus[^"]*"|role="status"/)
    expect(tpl, '催办按钮 aria-label').toMatch(/aria-label=/)
  })

  it('当前节点从行数据消费，未写死固定文本', () => {
    const text = src()
    expect(text, '当前节点未用行字段').toMatch(/activity|currentNode|currentActivity|nodeName|taskName/)
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    expect(tpl, '节点未由列表行渲染').toMatch(/\{\{[^}]*(activity|currentNode|currentActivity|nodeName)[^}]*\}\}/)
  })

  it('门面 listStarted/urgeTask 端点命中 fixture 已注册路由与动词，Object.assign 只追加不改既有', async () => {
    const facades = await import(FACADE)
    const o = facades.approvalTaskService as any
    expect(o.listStarted, 'listStarted 必须存在').toBeTruthy()
    await o.listStarted()
    expect(calls).toEqual([{ verb: 'post', path: '/api/processplatform/assemble/surface/work/list/my/paging/1/size/20' }])
    expect(o.urgeTask, 'urgeTask 必须追加').toBeTruthy()
    calls.length = 0
    await o.urgeTask('W-1')
    expect(calls).toEqual([{ verb: 'get', path: '/api/processplatform/service/processing/task/W-1/urge' }])
    const source = readFileSync(FACADE, 'utf8')
    expect(source, 'listStarted 路径保持不变').toContain('work/list/my/paging/1/size/20')
    expect(source, 'Object.assign approval 键仍在').toMatch(/Object\.assign\(apis, \{[\s\S]*?approval: approvalTaskService/)
    expect(source).toContain('workbench: workbenchService')
    expect(source).toContain('org: orgPersonService')
    expect(source).toContain('content: contentCenterService')
  })
})

describe('R9 路由切换与保护性零回归', () => {
  it('/app/approval/started 真改 component，不再 redirect 旧 ProcessWork', () => {
    expect(MAIN_TS).toMatch(/path: '\/app\/approval\/started',\s*name: 'StartedWorkView',\s*component: \(\) => import\('\.\/views\/StartedWorkView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/app\/approval\/started',\s*redirect:/)
  })

  it('旧 /app/process、58 别名、/login 兜底、其余 process redirect 与 ProcessWork.vue 零回归', () => {
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
    expect(MAIN_TS).toContain("component: () => import('./views/ProcessWork.vue')")
    expect(PW, 'ProcessWork.vue 必须本轮未改的旧混杂页').toContain('pressTask')
  })
})
