// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R6 P3-01 通讯录契约：/org/directory 去 redirect 空壳。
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
  it('OrgDirectoryView.vue 单一三栏主从，无 ?view= 切换与双详情入口（用户决策）', () => {
    expect(has(), '领域专属通讯录视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="org-directory-view"')
    const tpl = text.slice(text.indexOf('<template>'), text.lastIndexOf('</template>'))
    expect(tpl, '不得残留 ?view= 切换锚点').not.toContain('?view=')
    expect(text, '脚本不得再读取 view query').not.toContain('route.query.view')
    expect(tpl, '不得残留查看详情第二入口').not.toContain('person-detail-link')
    expect(tpl, '名册行须绑定 selectPerson').toContain('@click="selectPerson(person)"')
    expect(tpl, '详情抽屉须由选中态驱动').toContain('v-if="selectedPersonId"')
    expect(tpl, '详情抽屉须可关闭').toContain('@click="closeDetail"')
    expect(text, '选中态须按名赋值 selectedPersonId').toMatch(/selectedPersonId\.value\s*=\s*String\(person\.id/)
    for (const anchor of ['org-dept-tree', 'org-person-list', 'org-person-detail', 'org-master-detail']) {
      expect(tpl, '三栏结构缺 ' + anchor).toContain(anchor)
    }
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
      { verb: 'get', path: '/departments/tree' },
      { verb: 'post', path: '/organization/assemble/control/person/list/filter/1/size/20' },
      { verb: 'post', path: '/person/detail/p-1' },
    ])
    const source = readFileSync(FACADE, 'utf8')
    expect(source).toMatch(/Object\.assign\(apis, \{[^}]*org: orgPersonService/s)
    expect(source).toContain('workbench: workbenchService')
    expect(source).toContain('approval: approvalTaskService')
  })
})

describe('R6 路由切换与保护性零回归', () => {
  it('/org/directory 真改 component，不再 redirect 旧混杂页', () => {
    expect(MAIN_TS).toMatch(/path: '\/org\/directory',\s*name: 'OrgDirectoryView',\s*component: \(\) => import\('\.\/views\/OrgDirectoryView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/org\/directory',\s*redirect:/)
  })

  it('旧 /directory 别名与 58 旧别名彻底删除，login 兜底保留', () => {
    expect(MAIN_TS, '旧 /directory 别名已删除').not.toContain("path: 'directory'")
    expect(MAIN_TS).toContain("name: 'OrgDirectoryView'")
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })
})
