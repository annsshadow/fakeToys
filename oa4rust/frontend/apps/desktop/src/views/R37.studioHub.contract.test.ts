// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R37 PC 设计器中心聚合首页契约：消除 AppShell 侧栏「设计器中心」死链。
 * 根 /app/studio 注册真 component（非 redirect）；六卡来自 studioNav.children 单一数据源；
 * 三分区 role=region 严格相邻（禁 spacer 插空放水）；字段按名取值（禁 split/parts 位置拆分）；
 * 入口/空态/授权降级 role=status|alert 诚实占位，不造假数字、不硬编码角色表。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { studioNav, STUDIO_SUBPAGES } from '../ia/pcDomains'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'StudioHubView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const tpl = () => { const t = src(); return t.slice(t.indexOf('<template>'), t.lastIndexOf('</template>')) }

const A_OPEN = '<section class="glass-card studio-overview" role="region" aria-label="设计器概览">'
const B_OPEN = '<section class="glass-card studio-entry" role="region" aria-label="设计器入口">'
const C_OPEN = '<section class="glass-card studio-back" role="region" aria-label="返回工作台">'
function between(start: string, end: string): string {
  const text = tpl()
  const i = text.indexOf(start)
  if (i < 0) throw new Error('missing start anchor: ' + start)
  const j = text.indexOf(end, i + start.length)
  if (j < 0) throw new Error('missing end anchor: ' + end)
  return text.slice(i, j)
}

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ data: {} }),
    post: () => Promise.resolve({ data: {} }),
    put: () => Promise.resolve({ data: {} }),
    delete: () => Promise.resolve({ data: {} }),
  },
  useSession: () => ({ state: { user: null } }),
}))

describe('R37 PC 设计器中心聚合首页：根路由去死链 + 单一数据源六卡 + 三分区严格相邻', () => {
  it('1 /app/studio 根路由真注册 component 非 redirect，六子页/58别名/login兜底零改', () => {
    expect(has(), 'StudioHubView.vue 必须存在').toBe(true)
    expect(MAIN_TS, '根路由须 name=StudioHub + component + meta.title').toMatch(/path: '\/app\/studio',\s*name: 'StudioHub',\s*component: \(\) => import\('\.\/views\/StudioHubView\.vue'\),\s*meta: \{ title: '设计器中心' \}/)
    expect(MAIN_TS, '根路由不得是 redirect 空壳').not.toMatch(/path: '\/app\/studio',\s*redirect:/)
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 条 admin 别名一字不动').toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    for (const sub of STUDIO_SUBPAGES) expect(MAIN_TS, '六子页 redirect 保留 ' + sub).toContain("path: '/app/studio/" + sub + "'")
  })

  it('2 三分区顶层开标签在 openings 序列严格相邻，禁 spacer 插空放水', () => {
    const lines = tpl().split('\n')
    // 收集所有顶层开标签（恰好 4 空格缩进的 section/div/header）；内部元素缩进更深不计，spacer div 会被捕获从而破坏相邻
    const sectionLines = lines.filter((l) => /^ {4}<(section|div|header)\b/.test(l))
    const a = sectionLines.findIndex((l) => l.includes(A_OPEN))
    const b = sectionLines.findIndex((l) => l.includes(B_OPEN))
    const c = sectionLines.findIndex((l) => l.includes(C_OPEN))
    expect(a, '缺设计器概览段 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(b, '缺设计器入口段 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(c, '缺返回工作台段 role/aria-label').toBeGreaterThanOrEqual(0)
    expect(b, '设计器入口段未紧随概览段（疑似 spacer 插空）').toBe(a + 1)
    expect(c, '返回工作台段未紧随入口段（疑似 spacer 插空）').toBe(b + 1)
    expect(between(A_OPEN, B_OPEN), '概览切片归属').toContain('设计器概览')
    expect(between(B_OPEN, C_OPEN), '入口切片归属').toContain('设计器入口')
    expect(between(C_OPEN, '</section>'), '返回切片归属').toContain('/app/workbench/today')
  })

  it('3 六卡真消费 studioNav.children 单一数据源，字段按名无位置拆分', () => {
    const text = src()
    const entry = between(B_OPEN, C_OPEN)
    expect(text, '必须从 IA 兼容层 ../ia/pcDomains 导入 studioNav').toContain("import { studioNav } from '../ia/pcDomains'")
    expect(entry, '六卡未 v-for studioNav.children').toContain('v-for="child in studioNav.children"')
    expect(entry, ':to 未用 child.path').toContain(':to="child.path"')
    expect(entry, '未显示 child.label').toContain('{{ child.label }}')
    expect(entry, '入口非 router-link 真跳转').toContain('<router-link')
    expect(entry, '字段位置拆分 split 禁止').not.toMatch(/\.split\(/)
    expect(entry, '字段位置拆分 parts 禁止').not.toMatch(/parts\[\d+\]/)
    expect(entry, '字段下标取值禁止').not.toMatch(/\[0\]|\[1\]/)
    expect(studioNav.children.map((x) => x.path), '单一数据源须有六个真实子页路径').toEqual(STUDIO_SUBPAGES.map((k) => '/app/studio/' + k))
    expect(studioNav.children.map((x) => x.label)).toEqual(['流程设计', '表单设计', '查询设计', '门户设计', '内容设计', '配置设计'])
  })

  it('4 返回工作台真链接 + 诚实降级占位（role=status/alert，读 session 不硬编码角色表）', () => {
    const text = src()
    const back = between(C_OPEN, '</section>')
    const entry = between(B_OPEN, C_OPEN)
    expect(back, '返回工作台须真指 /app/workbench/today').toContain('to="/app/workbench/today"')
    expect(back, '不得死链 href="#"').not.toContain('href="#"')
    expect(entry, '空态须 role=status 诚实占位').toMatch(/role="status"/)
    expect(text, '授权降级须 role=alert 真实提示').toMatch(/role="alert"/)
    expect(text, '须读 session 判定授权状态').toContain('useSession')
    expect(text, '不得硬编码 admin/designer 角色表').not.toMatch(/=== 'admin'|=== 'designer'|'admin',\s*'designer'/)
    expect(text, '不得造假统计数字').not.toMatch(/共\s*\d+\s*个(设计器|入口)/)
  })

  it('5 data-testid + 三区块归属 + 受控入口职责边界（不做人员名册/搜索）', () => {
    const text = src()
    expect(text).toContain('data-testid="studio-hub-view"')
    const entry = between(B_OPEN, C_OPEN)
    expect(entry, '入口卡须用 child.key 作 key').toContain(':key="child.key"')
    expect(text, '概览须真实说明受控入口').toMatch(/受控|授权/)
    for (const sec of [between(A_OPEN, B_OPEN), entry, between(C_OPEN, '</section>')]) expect(sec, '每分区须有 h2 标题').toMatch(/<h2>/)
    expect(text, '不得混入人员名册职责').not.toMatch(/通讯录|人员清单/)
  })
})
