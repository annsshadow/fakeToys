// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R31 PC 内容栏目视图契约：/app/content/channels 去 redirect 空壳。
 * 后端 cms_entity_column_list → list_cms_entity_table('x_cms_column') 显式返回
 * id/name/parentId/sortOrder/description/status/createTime/updateTime；按名取值 + '—' 占位。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentChannelsView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const tpl = () => { const t = src(); return t.slice(t.indexOf('<template>'), t.lastIndexOf('</template>')) }

const A_OPEN = '<section class="glass-card overview-section" role="region" aria-label="栏目概览">'
const B_OPEN = '<section class="glass-card list-section" role="region" aria-label="栏目列表">'
const C_OPEN = '<section class="glass-card back-section" role="region" aria-label="返回内容中心">'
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
const listing = () => between(B_OPEN, C_OPEN)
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

describe('R31 PC 内容栏目视图：三区块 + 字段按名 + 门面真消费 + 四态无死控件', () => {
  it('1 三区块 role=region+aria-label 顺序栏目概览→栏目列表→返回内容中心，锚点切片非空', () => {
    expect(has(), '栏目视图必须存在').toBe(true)
    const text = tpl()
    const i = text.indexOf(A_OPEN), j = text.indexOf(B_OPEN), k = text.indexOf(C_OPEN)
    expect(i, '栏目概览分区缺 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(j, '栏目列表分区缺 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(k, '返回内容中心分区缺 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(i).toBeLessThan(j)
    expect(j).toBeLessThan(k)
    expect(overview()).toContain('栏目概览')
    expect(listing()).toContain('栏目列表')
    expect(back()).toContain('返回内容中心')
    expect(text, '视图 testid 缺失').toContain('data-testid="content-channels-view"')
  })

  it('2 main.ts channels 路由真改 component，file redirect 1→0，旧 redirect 清零、58别名/login兜底零回归', () => {
    expect(MAIN_TS, 'channels 路由未改 component').toMatch(/path: '\/app\/content\/channels',\s*name: 'ContentChannelsView',\s*component: \(\) => import\('\.\/views\/ContentChannelsView\.vue'\),\s*meta: \{ title: '内容中心 · 栏目' \}/)
    expect(MAIN_TS, 'channels 仍 redirect').not.toMatch(/path: '\/app\/content\/channels',\s*redirect:/)
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/file'/g)].length, 'R31 channels component 化后 file redirect 应降为 0').toBe(0)
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 条别名被改').toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(MAIN_TS, '旧 /app/file 入口一层 redirect 到 /app/content/files').toContain("{ path: 'file', redirect: '/app/content/files' }")
  })

  it('3 门面新增 listColumns() GET endpoint，Object.assign 只追加不改既有键', async () => {
    const aStart = FACADE_SRC.indexOf('export const contentCenterService')
    expect(aStart, 'contentCenterService 缺失').toBeGreaterThanOrEqual(0)
    const aEnd = FACADE_SRC.indexOf('\n}', aStart)
    const aBlock = FACADE_SRC.slice(aStart, aEnd)
    expect(aBlock, 'listColumns 未新增').toMatch(/listColumns:\s*\(\)\s*=>\s*api\.get\('\/api\/cms\/core\/entity\/column\/list'\)/)
    for (const m of ['listDocuments', 'getArticleDetail', 'listFolders', 'listFiles', 'uploadFile', 'listForReview', 'review'])
      expect(aBlock, '既有方法 ' + m + ' 被改').toContain(m + ':')
    for (const k of ['workbench: workbenchService', 'approval: approvalTaskService', 'org: orgPersonService', 'content: contentCenterService'])
      expect(FACADE_SRC, '顶层键 ' + k + ' 被改').toContain(k)
    expect([...FACADE_SRC.matchAll(/Object\.assign\(apis,/g)].length, '不得新增顶层 Object.assign').toBe(1)
    const facade = await import(FACADE)
    const svc = facade.contentCenterService as any
    await svc.listColumns()
    expect(calls).toEqual([{ verb: 'get', path: '/api/cms/core/entity/column/list' }])
  })

  it('4 字段按名显式取值 + 破折号占位，禁 split/parts 位置拆分与伪造 id（后端真实字段口径）', () => {
    expect(has()).toBe(true)
    const text = src(), b = listing()
    expect(b, '缺列表行渲染').toContain('v-for="row in rows"')
    for (const f of ['row.name', 'row.parentId', 'row.sortOrder', 'row.status', 'row.updateTime', 'row.description'])
      expect(b, '字段未按名取值: ' + f).toContain(f)
    expect(b, '缺空值占位').toMatch(/\?\?\s*'—'/)
    expect(overview(), '缺数据源说明').toContain('数据源')
    expect(text, '禁 split 位置拆分').not.toMatch(/\.split\(/)
    expect(text, '禁 parts[n] 位置拆分').not.toMatch(/parts\[\d+\]/)
    expect(text, '禁伪造栏目 id').not.toMatch(/column-\d+|col-\d+|view-\d+/)
    expect(text, '禁造假成功').not.toMatch(/操作成功|保存成功/)
  })

  it('5 四态严格相邻链 + error role=alert 重试 + reload 真 invalidateQueries', () => {
    expect(has()).toBe(true)
    const b = listing()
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
    expect(b, '缺空态').toContain('暂无')
    const es = b.indexOf('role="alert"')
    const eb = b.slice(es, b.indexOf('</div>', es))
    expect(eb, '错误态缺重试').toMatch(/@click="reload"/)
    expect(src(), 'reload 未真 invalidateQueries').toMatch(/function reload\(\)[^}]*invalidateQueries/)
  })

  it('6 无死筛选控件（R16b-F2）：禁 select/checkbox/筛选按钮', () => {
    expect(has()).toBe(true)
    const text = src()
    expect(text, '禁死筛选 select').not.toMatch(/<select/)
    expect(text, '禁死筛选 checkbox').not.toMatch(/type="checkbox"/)
    expect(text, '禁死筛选按钮文案').not.toMatch(/按状态筛选|按栏目筛选|按时间筛选/)
  })

  it('7 返回内容中心 router-link 真指向 /app/content/documents；守卫视图与门面锚点原样', () => {
    expect(has()).toBe(true)
    const c = back()
    expect(c, '未指向内容中心').toContain('/app/content/documents')
    expect(c, '不是 router-link').toContain('<router-link')
    expect(MAIN_TS, 'documents 路由被破坏').toMatch(/path: '\/app\/content\/documents',\s*name: 'ContentDocumentsView'/)
    expect(MAIN_TS, 'files 路由被破坏').toMatch(/path: '\/app\/content\/files',\s*name: 'ContentFilesView'/)
    expect(FACADE_SRC, '门面导出被破坏').toContain('export const contentCenterService')
  })
})
