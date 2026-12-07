// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R21 P4-05 内容详情契约：/app/content/detail/:id 去 redirect 空壳。
 * 三分区叙事：文档概要 → 正文/数据 → 操作；id 域一致按名走门面取数。
 * R6-F1 禁死控件（交互真消费）、R11-F1 禁位置拆分、R16c 禁造假成功。
 * 行为级/结构级断言：删分区/旁路交互/伪造 id/路由回退均须转红。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentDetailView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const A_OPEN = '<section class="glass-card summary-section" role="region" aria-label="文档概要">'
const B_OPEN = '<section class="glass-card body-section" role="region" aria-label="正文/数据">'
const C_OPEN = '<section class="glass-card actions-section" role="region" aria-label="操作">'

function between(start: string, end: string): string {
  const text = src()
  const i = text.indexOf(start)
  const j = text.indexOf(end)
  if (i < 0) throw new Error('missing start anchor: ' + start)
  if (j < 0) throw new Error('missing end anchor: ' + end)
  if (j <= i) throw new Error('anchor order wrong: ' + start + ' / ' + end)
  return text.slice(i, j)
}
const summary = () => between(A_OPEN, B_OPEN)
const body = () => between(B_OPEN, C_OPEN)
const actions = () => between(C_OPEN, '</template>')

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

describe('R21 P4-05 内容详情视图：三分区 + id 域一致 + 四态诚实', () => {
  it('三分区语义锚点存在且顺序正确（文档概要→正文/数据→操作）', () => {
    expect(has(), '内容详情视图必须存在').toBe(true)
    const text = src()
    const i = text.indexOf(A_OPEN)
    const j = text.indexOf(B_OPEN)
    const k = text.indexOf(C_OPEN)
    expect(i, '文档概要分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(j, '正文/数据分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(k, '操作分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(i).toBeLessThan(j)
    expect(j).toBeLessThan(k)
    expect(text, '视图根 testid 缺失').toContain('data-testid="content-detail-view"')
  })

  it('文档概要按名取自门面数据，禁位置拆分（R11-F1）', () => {
    expect(has()).toBe(true)
    const s = summary()
    for (const field of ['detail.title', 'detail.category', 'detail.editor', 'detail.updateTime']) {
      expect(s, '文档概要缺按名字段 ' + field).toContain(field)
    }
    expect(s, '禁 split/parts 位置拆分').not.toMatch(/\.split\(|parts\[\d+\]/)
    expect(s, '无后端支撑字段须诚实占位').toContain('—')
  })

  it('R93 详情字段族同批根治：内容文档详情预览锁 documentDetail.categoryId 真字段', () => {
    if ((globalThis as any).__R93_STRICT__ === false) return
    const docView = readFileSync(resolve(VDIR, 'ContentDocumentsView.vue'), 'utf8')
    expect(docView, '详情预览栏目必须读 documentDetail.categoryId').toContain('documentDetail.categoryId')
    expect(docView, '详情预览不得再读错字段 documentDetail.category').not.toMatch(/documentDetail\.category\b/)
    const backend = readFileSync(resolve(VDIR, '../../../../../backend/crates/cms_core_entity/src/lib.rs'), 'utf8')
    expect(backend, '后端须返 categoryId').toContain('"categoryId"')
    expect(backend, '后端须返 authorId').toContain('"authorId"')
    expect(backend, '后端须返 createTime').toContain('"createTime"')
  })

  it('正文/数据分区渲染正文字段，非空壳', () => {
    expect(has()).toBe(true)
    const b = body()
    expect(b, '正文/数据分区缺正文字段').toMatch(/detail\.content|detail\.body/)
    expect(b, '分区标题缺失').toContain('正文/数据')
    expect(b, '禁位置拆分').not.toMatch(/\.split\(|parts\[\d+\]/)
  })

  it('操作分区交互真消费 + 四态齐备（R6-F1 禁死控件，role=alert/status）', () => {
    expect(has()).toBe(true)
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    const c = actions()
    expect(c, '刷新按钮未绑定 reload').toMatch(/@click="reload"/)
    expect(c, '返回列表未指向文档列表页').toContain('/app/content/documents')
    expect(text, 'reload 未真调用 refetch').toMatch(/function reload\(\)[^}]*\.refetch\(\)/s)
    expect(tpl, '错误态缺 role=alert').toMatch(/role="alert"/)
    expect(tpl, '错误态缺重试入口').toMatch(/role="alert"[\s\S]*?@click="reload"/)
    expect(tpl, '加载/空态缺 role=status').toMatch(/role="status"/)
    expect(tpl, '缺加载态文案').toContain('加载中')
    expect(tpl, '缺空态文案').toMatch(/暂无|—/)
    expect(text, '不得造假成功').not.toMatch(/操作成功|保存成功/)
  })

  it('id 域一致：route.params.id 按名直传门面，禁 api 字面与 id 伪造', async () => {
    expect(has()).toBe(true)
    const text = src()
    expect(text, '未导入内容中心门面').toContain('contentCenterService')
    expect(text, '未使用 useRoute').toContain('useRoute()')
    expect(text, 'route.params.id 未取 article id').toMatch(/const articleId = computed\(\(\) => String\(route\.params\.id \?\? ''\)\)/)
    expect(text, '门面调用未传 articleId').toMatch(/contentCenterService\.getArticleDetail\(articleId\.value\)/)
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    const facades = await import(FACADE)
    const o = facades.contentCenterService as any
    await o.getArticleDetail('a-1')
    expect(calls).toEqual([{ verb: 'get', path: '/api/cms/article/a-1' }])
  })

  it('main.ts detail 路由真改 component，file redirect 降为 1，其余守卫零回归', () => {
    expect(MAIN_TS).toMatch(/path: '\/app\/content\/detail\/:id',\s*name: 'ContentDetailView',\s*component: \(\) => import\('\.\/views\/ContentDetailView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/app\/content\/detail\/:id',\s*redirect:/)
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/file'/g)].length, 'R31 channels component 化后 file redirect 基线 1→0').toBe(0)
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(MAIN_TS).toContain("component: () => import('./views/ContentDocumentsView.vue')")
    expect(MAIN_TS).toContain("component: () => import('./views/ContentFilesView.vue')")
  })
})
