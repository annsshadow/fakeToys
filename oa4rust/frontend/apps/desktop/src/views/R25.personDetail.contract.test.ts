// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R25 P3-02 人员详情深链契约：/org/person/:id 去 redirect 空壳。
 * 三分区叙事：基本信息 → 身份与角色 → 返回通讯录；id 域一致按名走门面取数。
 * R6-F1 禁死控件、R11-F1 禁位置拆分、R15/R16c 禁错域伪造与造假成功。
 * 行为级/结构级断言：删分区/旁路交互/伪造 id/路由回退均须转红。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { textOrDash } from '../utils/display'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'PersonDetailView.vue')
const DISPLAY_TS = resolve(VDIR, '../utils/display.ts')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const A_OPEN = '<section class="o2-card basic-section" role="region" aria-label="基本信息">'
const B_OPEN = '<section class="o2-card identity-section" role="region" aria-label="身份与角色">'
const C_OPEN = '<section class="o2-card back-section" role="region" aria-label="返回通讯录">'

function between(start: string, end: string): string {
  const text = src()
  const i = text.indexOf(start)
  const j = text.indexOf(end)
  if (i < 0) throw new Error('missing start anchor: ' + start)
  if (j < 0) throw new Error('missing end anchor: ' + end)
  if (j <= i) throw new Error('anchor order wrong: ' + start + ' / ' + end)
  return text.slice(i, j)
}
const basic = () => between(A_OPEN, B_OPEN)
const identity = () => between(B_OPEN, C_OPEN)
const back = () => between(C_OPEN, '</template>')
function loadTextOrDash(code: string): (value: unknown) => string {
  const start = code.indexOf('export function textOrDash')
  const end = code.indexOf('\n}', start) + 2
  const body = code
    .slice(start, end)
    .replace('export function textOrDash(value: unknown): string', 'function textOrDash(value)')
  return new Function(body + '\nreturn textOrDash')() as (value: unknown) => string
}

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

describe('R25 P3-02 人员详情深链视图：三分区 + id 域一致 + 四态诚实', () => {
  it('三分区语义锚点存在且顺序正确（基本信息→身份与角色→返回通讯录）', () => {
    expect(has(), '人员详情视图必须存在').toBe(true)
    const text = src()
    const i = text.indexOf(A_OPEN)
    const j = text.indexOf(B_OPEN)
    const k = text.indexOf(C_OPEN)
    expect(i, '基本信息分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(j, '身份与角色分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(k, '返回通讯录分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(i).toBeLessThan(j)
    expect(j).toBeLessThan(k)
    expect(text, '视图根 testid 缺失').toContain('data-testid="person-detail-view"')
  })

  it('基本信息按名取自门面数据，禁位置拆分（R11-F1）', () => {
    expect(has()).toBe(true)
    const s = basic()
    for (const field of ['detail.name', 'detail.userName', 'detail.credential', 'detail.person', 'detail.unitName', 'detail.unit', 'detail.cell', 'detail.phone', 'detail.email']) {
      expect(s, '基本信息缺按名字段 ' + field).toContain(field)
    }
    expect(s, '禁 split/parts 位置拆分').not.toMatch(/\.split\(|parts\[\d+\]/)
    // t64：占位不再写成裸 '—'，由 textOrDash 统一提供；锁「五字段都被它包裹」且「它确实回退 '—'」。
    for (const expr of ['textOrDash(detail.name', 'textOrDash(detail.person', 'textOrDash(detail.unitName', 'textOrDash(detail.cell', 'textOrDash(detail.email']) {
      expect(s, '字段未经统一空值兜底 ' + expr).toContain(expr)
    }
    expect(s, "不应再有裸 ?? '—'").not.toContain("?? '—'")
    expect(textOrDash(''), '空串必须回退占位').toBe('—')
    expect(textOrDash('   '), '全空白必须回退占位').toBe('—')
  })

  it("反证：textOrDash 退化为恒 String(value ?? '') 时占位断言必须失守（t64）", () => {
    const source = readFileSync(DISPLAY_TS, 'utf8')
    expect(loadTextOrDash(source)('   '), '加载器须真实可用').toBe('—')
    const anchor = "text === '' ? '—' : text"
    expect(source, '空白判断锚点须存在').toContain(anchor)
    const mutated = source.replace(anchor, "String(value ?? '')")
    expect(mutated, '反证注入须命中').not.toBe(source)
    const naive = loadTextOrDash(mutated)
    expect(naive(''), '退化实现不再回退占位').toBe('')
    expect(naive('   '), '退化实现不再回退占位').toBe('   ')
    expect(() => expect(naive('')).toBe(textOrDash('')), '正断言必须能抓住退化').toThrow()
  })

  it('身份与角色分区渲染身份/角色/组织字段，非空壳', () => {
    expect(has()).toBe(true)
    const b = identity()
    for (const field of ['detail.identityList', 'detail.roleList', 'detail.unitList']) {
      expect(b, '身份与角色缺字段 ' + field).toContain(field)
    }
    expect(b, '分区标题缺失').toContain('身份与角色')
    expect(b, '禁位置拆分').not.toMatch(/\.split\(|parts\[\d+\]/)
  })

  it('返回分区交互真消费 + 四态齐备（R6-F1 禁死控件，role=alert/status）', () => {
    expect(has()).toBe(true)
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.lastIndexOf('</template>'))
    const c = back()
    expect(c, '返回通讯录未指向通讯录页').toContain('/org/directory')
    expect(c, '刷新按钮未绑定 reload').toMatch(/@click="reload"/)
    expect(text, 'reload 未真调用 refetch').toMatch(/function reload\(\)[^}]*\.refetch\(\)/s)
    const errStart = tpl.indexOf('role="alert"')
    expect(errStart, '错误态缺 role=alert').toBeGreaterThanOrEqual(0)
    const errBlock = tpl.slice(errStart, tpl.indexOf('</div>', errStart))
    expect(errBlock, '错误态缺重试入口').toMatch(/@click="reload"/)
    expect(tpl, '加载/空态缺 role=status').toMatch(/role="status"/)
    expect(tpl, '缺加载态文案').toContain('加载中')
    expect(tpl, '缺空态文案').toMatch(/暂无|—/)
    expect(text, '不得造假成功').not.toMatch(/操作成功|保存成功/)
  })

  it('id 域一致：route.params.id 按名直传门面，禁 api 字面与 id 伪造', async () => {
    expect(has()).toBe(true)
    const text = src()
    expect(text, '未导入人员门面').toContain('orgPersonService')
    expect(text, '未使用 useRoute').toContain('useRoute()')
    expect(text, 'route.params.id 未取人员 id').toMatch(/const personId = computed\(\(\) => String\(route\.params\.id \?\? ''\)\)/)
    expect(text, '门面调用未传 personId').toMatch(/orgPersonService\.getPersonDetail\(personId\.value\)/)
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    const facades = await import(FACADE)
    const o = facades.orgPersonService as any
    await o.getPersonDetail('p-1')
    expect(calls).toEqual([{ verb: 'post', path: '/person/detail/p-1' }])
  })

  it('main.ts person 路由真改 component，通讯录/别名/兜底零回归', () => {
    expect(MAIN_TS, 'person 深链未改 component').toMatch(/path: '\/org\/person\/:id',\s*name: 'PersonDetailView',\s*component: \(\) => import\('\.\/views\/PersonDetailView\.vue'\),\s*meta: \{ title: '人员详情' \}/)
    expect(MAIN_TS, 'person 深链仍为 redirect').not.toMatch(/path: '\/org\/person\/:id',\s*redirect:/)
    expect(MAIN_TS, 'org/directory 路由被破坏').toMatch(/path: '\/org\/directory',\s*name: 'OrgDirectoryView',\s*component: \(\) => import\('\.\/views\/OrgDirectoryView\.vue'\)/)
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })
})
