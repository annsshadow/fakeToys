// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R6 P3-01 通讯录契约：/app/org/directory 去 redirect 空壳。
 * 一页主从：部门树 + 人员搜索/列表 + 人员详情；数据全走 orgPersonService；
 * 路由真改 component；断言可失败：路由回退、门面篡改均会变红。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VIEW_DIR = import.meta.dirname
const VIEW = resolve(VIEW_DIR, 'OrgDirectoryView.vue')
const MAIN_TS = readFileSync(resolve(VIEW_DIR, '../main.ts'), 'utf8')
const FACADE = resolve(VIEW_DIR, '../../../../packages/apis/src/domainFacades.ts')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string, _body?: unknown) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string, _body?: unknown) => { calls.push({ verb: 'put', path }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
    upload: (path: string) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0 })

describe('R6 P3-01 通讯录视图：一页主从闭环', () => {
  it('OrgDirectoryView.vue 存在且 ?view 三态在 template 真实生效（非死按钮）', () => {
    expect(has(), '领域专属通讯录视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="org-directory-view"')
    expect(text, '读取 view query').toMatch(/route.query.view/)
    // R6b F1/F2：字符串提及三态不够，必须是 template 基于 view 的真实消费点。
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    // 三态入口：名册/部门树 tab 与「查看详情」入口（?view=detail 可达）。
    expect(tpl, '缺少名册 tab 入口').toMatch(/<router-link[^>]*\?view=directory/)
    expect(tpl, '缺少部门树 tab 入口').toMatch(/<router-link[^>]*\?view=orgchart/)
    expect(tpl, '缺少 ?view=detail 详情入口').toMatch(/\?view=detail/)
    // 基于 view 的面板显隐/高亮：至少两处 v-bind 类或 v-if/v-show 消费 view。
    const viewConsumers = tpl.match(/:(?:class|aria-current)="[^"]*\bview\b[^"]*"|v-(?:if|show)="[^"]*\bview\b[^"]*"/g) ?? []
    expect(viewConsumers.length, 'template 必须至少两处基于 view 的显隐/高亮消费点').toBeGreaterThanOrEqual(2)
    // 三态语义字符串保留（原断言不删，作为补充）。
    expect(text).toContain('directory')
    expect(text).toContain('orgchart')
    expect(text).toContain('detail')
  })

  it('一页一职责：部门树 + 人员搜索/列表 + 人员详情同页主从布局', () => {
    const text = src()
    expect(text, '部门树区块').toContain('org-dept-tree')
    expect(text, '人员搜索区块').toContain('org-person-search')
    expect(text, '人员列表区块').toContain('org-person-list')
    expect(text, '人员详情区块').toContain('org-person-detail')
    expect(text, '主从布局').toContain('org-master-detail')
  })

  it('数据全走 orgPersonService 门面，不新增 api 字面端点', () => {
    const text = src()
    expect(text).toContain('orgPersonService.getDepartmentTree')
    expect(text).toContain('orgPersonService.searchPeople')
    expect(text).toContain('orgPersonService.getPersonDetail')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
  })

  it('orgPersonService 三条端点动词/路径命中后端已注册路由，Object.assign 只追加新键', async () => {
    const facades = await import(FACADE)
    const o = facades.orgPersonService as any
    expect(o, 'orgPersonService 必须导出').toBeTruthy()
    await o.getDepartmentTree()
    await o.searchPeople({ name: 'x' })
    await o.getPersonDetail('p-1')
    expect(calls).toEqual([
      { verb: 'get', path: '/api/departments/tree' },
      { verb: 'post', path: '/api/express/person/list' },
      { verb: 'post', path: '/api/person/detail/p-1' },
    ])
    const source = readFileSync(FACADE, 'utf8')
    expect(source).toMatch(/Object\.assign\(apis, \{[^}]*org: orgPersonService/s)
    expect(source).toContain('workbench: workbenchService')
    expect(source).toContain('approval: approvalTaskService')
  })
})

describe('R6 路由切换与保护性零回归', () => {
  it('/app/org/directory 真改 component，不再 redirect 旧混杂页', () => {
    expect(MAIN_TS).toMatch(/path: '\/app\/org\/directory',\s*name: 'OrgDirectoryView',\s*component: \(\) => import\('\.\/views\/OrgDirectoryView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/app\/org\/directory',\s*redirect:/)
  })

  it('旧 /app/directory、58 别名、/login 兜底与 5 条 process redirect 零回归', () => {
    expect(MAIN_TS).toContain("{ path: 'directory', redirect: '/app/org/directory' }")
    expect(MAIN_TS).toContain("name: 'OrgDirectoryView'")
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
  })
})
