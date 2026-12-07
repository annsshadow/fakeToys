// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const dir = import.meta.dirname
const src = readFileSync(join(dir, 'recycle.vue'), 'utf8')
const pagesJson = readFileSync(join(dir, '../../pages.json'), 'utf8')
const indexSrc = readFileSync(join(dir, '../index/index.vue'), 'utf8')

function goDocBody(s: string): string {
  const m = s.match(/function goDoc\(\)\s*\{([\s\S]*?)\n\}/)
  return m ? m[1] : ''
}
function scriptPart(s: string): string {
  const a = s.indexOf('<script')
  const b = s.indexOf('</script>')
  return a >= 0 && b > a ? s.slice(a, b + 9) : ''
}
function blockWith(s: string, anchor1: string, anchor2: string): string {
  const i = s.indexOf(anchor1)
  if (i < 0) return ''
  const tail = s.slice(i)
  const end = tail.indexOf('</view>')
  const b = end >= 0 ? tail.slice(0, end) : tail
  return b.includes(anchor2) ? b : ''
}

describe('R72 回收站去文档入口 navigateTo→switchTab', () => {
  it('① goDoc 使用 switchTab 且 URL 逐字保留', () => {
    const body = goDocBody(src)
    expect(body).toContain("uni.switchTab({ url: '/pages/doc/doc' })")
  })

  it('② goDoc 不再 navigateTo 到 tabBar 文档页', () => {
    const body = goDocBody(src)
    expect(body).not.toContain("uni.navigateTo")
  })

  it('③ pages.json doc 注册且位于 tabBar.list', () => {
    const pj = JSON.parse(pagesJson)
    expect(pj.pages.some((p: any) => p.path === 'pages/doc/doc')).toBe(true)
    expect(pj.tabBar.list.some((t: any) => t.pagePath === 'pages/doc/doc')).toBe(true)
  })

  it('④ index.vue TAB_BAR_PAGES 含 doc 且 goTab 用 switchTab 分发', () => {
    expect(indexSrc).toContain("'/pages/doc/doc'")
    expect(indexSrc).toMatch(/TAB_BAR_PAGES\.includes\(url\)[\s\S]{0,160}uni\.switchTab\(\{ url \}\)/)
  })

  it('⑤ mock uni 执行 goDoc 调 switchTab 不调 navigateTo（行为级）', () => {
    const calls: Array<[string, any]> = []
    const uni = {
      switchTab: (o: any) => { calls.push(['switchTab', o]) },
      navigateTo: (o: any) => { calls.push(['navigateTo', o]) },
    }
    new Function('uni', goDocBody(src))(uni)
    expect(calls.length).toBe(1)
    expect(calls[0][0]).toBe('switchTab')
    expect(calls[0][1].url).toBe('/pages/doc/doc')
    expect(calls.some(c => c[0] === 'navigateTo')).toBe(false)
  })

  it('⑥ 空态去文档入口 a11y 三属性保留（R554 锁）', () => {
    const b = blockWith(src, 'class="empty-guide-link ai-pressable primary"', '@tap="goDoc"')
    expect(b).toContain('@tap="goDoc"')
    expect(b).toContain('@keydown.enter="goDoc"')
    expect(b).toContain('@keydown.space.prevent="goDoc"')
  })

  it('⑦ 三守卫 URL 与 goDoc 锚点仍在（零回归）', () => {
    expect(scriptPart(src)).toContain('function goDoc() {')
    expect(src).toContain("url: '/pages/doc/doc'")
    const r22 = readFileSync(join(dir, 'R22.recycleSections.contract.test.ts'), 'utf8')
    const r554 = readFileSync(join(dir, '../R554.recycleKeyboardA11y.contract.test.ts'), 'utf8')
    const eg = readFileSync(join(dir, '../emptyGuide.emptyState.test.ts'), 'utf8')
    expect(r22).toContain("url: '/pages/doc/doc'")
    expect(r554).toContain("url: '/pages/doc/doc'")
    expect(eg).toContain("fn: 'goDoc'")
  })

  it('⑧ 三点实证 N/A；其余业务锚点零改', () => {
    expect(src).toContain('recycleApi.list()')
    expect(src).toContain('recycleApi.remove(id)')
    expect(src).toContain('recycleApi.empty()')
    expect(src).toContain('createLatestGate()')
  })
})
