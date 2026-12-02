// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R33 PC 组织架构视图契约：/app/org/team 去 redirect 空壳。
 * 后端 u2_org.rs departments_tree 真实字段 id/name/parentId/level/children（children 由 parent_id 组装），
 * 前端经 orgPersonService.getDepartmentTree() GET /api/departments/tree 取 response.data.data。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'OrgChartView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const tpl = () => { const t = src(); return t.slice(t.indexOf('<template>'), t.lastIndexOf('</template>')) }

const A_OPEN = '<section class="glass-card overview-section" role="region" aria-label="架构概览">'
const B_OPEN = '<section class="glass-card tree-section" role="region" aria-label="部门层级树">'
const C_OPEN = '<section class="glass-card back-section" role="region" aria-label="返回通讯录">'
function between(start: string, end: string): string {
  const text = tpl()
  const i = text.indexOf(start)
  const j = text.indexOf(end, i + start.length)
  if (i < 0) throw new Error('missing start anchor: ' + start)
  if (j < 0) throw new Error('missing end anchor: ' + end)
  if (j <= i) throw new Error('anchor order wrong')
  return text.slice(i, j)
}
const overview = () => between(A_OPEN, B_OPEN)
const treeSection = () => between(B_OPEN, C_OPEN)
const back = () => between(C_OPEN, '</section>')

const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => { calls.push({ verb: 'get', path: p }); return Promise.resolve({ data: {} }) },
    post: (p: string, _b?: unknown) => { calls.push({ verb: 'post', path: p }); return Promise.resolve({ data: {} }) },
    put: (p: string, _b?: unknown) => { calls.push({ verb: 'put', path: p }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0 })

describe('R33 PC 组织架构：三区块 + 真部门树字段 + 门面真消费 + 四态无死控件', () => {
  it('1 三区块 role=region+aria-label 顺序架构概览→部门层级树→返回通讯录，锚点切片严格归属', () => {
    expect(has(), '组织架构视图必须存在').toBe(true)
    const text = tpl()
    const i = text.indexOf(A_OPEN), j = text.indexOf(B_OPEN), k = text.indexOf(C_OPEN)
    expect(i, '架构概览分区缺 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(j, '部门层级树分区缺 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(k, '返回通讯录分区缺 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(i).toBeLessThan(j)
    expect(j).toBeLessThan(k)
    expect(overview(), '概览切片应含部门总数').toContain('部门总数')
    expect(treeSection(), '树切片应含部门层级树').toContain('部门层级树')
    expect(back(), '返回切片应含返回通讯录').toContain('返回通讯录')
    expect(text, '视图 testid 缺失').toContain('data-testid="org-chart-view"')
  })

  it('2 main.ts /app/org/team 真改 component；file/process redirect 基线、58 别名、login 兜底与相邻路由零回归', () => {
    expect(MAIN_TS, 'team 路由未改 component').toMatch(/path: '\/app\/org\/team',\s*name: 'OrgChartView',\s*component: \(\) => import\('\.\/views\/OrgChartView\.vue'\),\s*meta: \{ title: '组织架构' \}/)
    expect(MAIN_TS, 'team 仍 redirect').not.toMatch(/path: '\/app\/org\/team',\s*redirect:/)
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/org'/g)].length, 'org redirect 清零').toBe(0)
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/file'/g)].length, 'file redirect 基线 0 未动').toBe(0)
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 条别名被改').toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(MAIN_TS, 'directory 路由被破坏').toMatch(/path: '\/app\/org\/directory',\s*name: 'OrgDirectoryView'/)
    expect(MAIN_TS, 'person 路由被破坏').toMatch(/path: '\/app\/org\/person\/:id',\s*name: 'PersonDetailView'/)
  })

  it('3 复用门面 getDepartmentTree：GET /api/departments/tree 真执行，门面零改', async () => {
    const aStart = FACADE_SRC.indexOf('export const orgPersonService')
    expect(aStart, 'orgPersonService 缺失').toBeGreaterThanOrEqual(0)
    const aEnd = FACADE_SRC.indexOf('\n}', aStart)
    const aBlock = FACADE_SRC.slice(aStart, aEnd)
    expect(aBlock, 'getDepartmentTree 缺失').toMatch(/getDepartmentTree:\s*\(\)\s*=>\s*api\.get\('\/api\/departments\/tree'\)/)
    for (const m of ['searchPeople', 'getPersonDetail']) expect(aBlock, '既有方法 ' + m + ' 被改').toContain(m + ':')
    expect([...FACADE_SRC.matchAll(/Object\.assign\(apis,/g)].length, '顶层 Object.assign 计数被改').toBe(1)
    const facade = await import(FACADE)
    const svc = facade.orgPersonService as any
    await svc.getDepartmentTree()
    expect(calls).toEqual([{ verb: 'get', path: '/api/departments/tree' }])
    expect(src(), '视图未调用门面方法').toContain('orgPersonService.getDepartmentTree()')
  })

  it('4 后端真实字段按名显式（id/name/parentId/level/children）+ 递归渲染 children + 破折号占位，禁位置拆分/伪造 id', () => {
    expect(has()).toBe(true)
    const text = src(), b = treeSection()
    for (const f of ['dept.id', 'dept.name', 'dept.parentId', 'dept.level'])
      expect(b, '字段未按名渲染: ' + f).toContain(f)
    expect(b, '层级节点缺 org-node 标记').toMatch(/class="[^"]*org-node/)
    expect(text, '递归函数未消费 children').toMatch(/flattenNodes\([^)]*\.children\s*\?\?\s*\[\]/)
    expect(b, '缺层级展开渲染').toContain('v-for="dept in flatRows"')
    expect(text, '缺深度缩进').toContain('dept.depth')
    expect(b, '缺空值占位').toMatch(/\?\?\s*'—'/)
    expect(text, '禁 split 位置拆分').not.toMatch(/\.split\(/)
    expect(text, '禁 parts[n] 位置拆分').not.toMatch(/parts\[\d+\]/)
    expect(text, '禁伪造部门 id').not.toMatch(/unit-\d+|dept-\d+|org-\d+/)
    expect(text, '禁造假成功').not.toMatch(/操作成功|保存成功/)
  })

  it('5 四态严格相邻链（loading/error role=alert+重试/empty role=status/正常树）+ reload 真 invalidateQueries', () => {
    expect(has()).toBe(true)
    const b = treeSection()
    const openings: Array<{ line: string; idx: number }> = []
    b.split('\n').forEach((line, idx) => { if (/v-if=|v-else-if=|v-else/.test(line)) openings.push({ line, idx }) })
    expect(openings.length, '四态链数不足').toBeGreaterThanOrEqual(4)
    expect(openings[0].line).toContain('v-if=')
    expect(openings[0].line).toContain('role="status"')
    expect(openings[1].line).toContain('v-else-if=')
    expect(openings[1].line).toContain('role="alert"')
    expect(openings[2].line).toContain('v-else-if=')
    expect(openings[2].line).toContain('role="status"')
    expect(openings[3].line).toContain('v-else')
    expect(openings[1].idx).toBe(openings[0].idx + 1)
    expect(openings[2].idx).toBe(openings[1].idx + 1)
    expect(openings[3].idx).toBe(openings[2].idx + 1)
    expect(b, '缺加载态').toContain('加载中')
    expect(b, '缺空态').toContain('暂无部门')
    const es = b.indexOf('role="alert"')
    const eb = b.slice(es, b.indexOf('</div>', es))
    expect(eb, '错误态缺重试').toMatch(/@click="reload"/)
    expect(src(), 'reload 未真 invalidateQueries').toMatch(/function reload\(\)[^}]*invalidateQueries/)
  })

  it('6 职责边界：只看部门层级，不做人员名册/搜索；无死控件（R16b-F2）', () => {
    expect(has()).toBe(true)
    const text = src(), b = treeSection()
    expect(b, '缺部门层级树标题').toContain('部门层级树')
    expect(text, '本页不应出现人员名册').not.toMatch(/人员名册|人员列表/)
    expect(text, '本页不应有搜索框').not.toMatch(/<input|搜索姓名|搜索人员/)
    expect(text, '禁死筛选 select').not.toMatch(/<select/)
    expect(text, '禁死筛选 checkbox').not.toMatch(/type="checkbox"/)
    expect(text, '禁死筛选按钮文案').not.toMatch(/按状态筛选|按部门筛选|按时间筛选/)
  })

  it('7 返回通讯录 router-link 真指向 /app/org/directory；职责边界与守卫锚点原样', () => {
    expect(has()).toBe(true)
    const c = back()
    expect(c, '未指向通讯录').toContain('/app/org/directory')
    expect(c, '不是 router-link').toContain('<router-link')
    expect(c, '返回文案缺失').toContain('返回通讯录')
    expect(MAIN_TS, 'directory 路由被破坏').toMatch(/path: '\/app\/org\/directory',\s*name: 'OrgDirectoryView',\s*component: \(\) => import\('\.\/views\/OrgDirectoryView\.vue'\)/)
    expect(FACADE_SRC, '门面导出被破坏').toContain('export const orgPersonService')
  })
})
