// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './index.vue')
const SRC = readFileSync(P, 'utf8')
const PAGES = JSON.parse(readFileSync(resolve(import.meta.dirname, '../../pages.json'), 'utf8'))
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

const HEAD_SCRIPT = 'a3aef1c3ba7443ba788f79e3a769ba90bdbccd6fe0944440f94de4d5f4ac80f6'
const HEAD_STYLE = 'c8a19b6972e23cf5adbe4d248e9042eb27adbb704bffcff0bc015ea748309251'
const TABBAR = ['/pages/index/index', '/pages/process/process', '/pages/contacts/contacts', '/pages/doc/doc', '/pages/mine/mine']

const SCRIPT = SRC.slice(0, SRC.indexOf('<template>'))
const STYLE = SRC.slice(SRC.indexOf('<style scoped>'))

function cellLine(label: string): string {
  const line = SRC.split('\n').find(l => l.includes('class="cell') && l.includes('aria-label="' + label + '"'))
  if (!line) throw new Error('missing cell line: ' + label)
  return line
}
function handlerExprs(line: string): string[] {
  const out: string[] = []
  for (const re of [/@tap="([^"]+)"/, /@keydown\.enter="([^"]+)"/, /@keydown\.space\.prevent="([^"]+)"/]) {
    const m = line.match(re)
    if (m) out.push(m[1])
  }
  return out
}
function fnBody(name: string): string {
  const m = SRC.match(new RegExp('function ' + name + '\\(url: string\\)\\s*\\{([\\s\\S]*?)\\n\\}'))
  return m ? m[1] : ''
}
function tabBarLiteral(): any[] {
  const key = 'const TAB_BAR_PAGES = '
  const s = SRC.indexOf(key)
  if (s < 0) throw new Error('missing TAB_BAR_PAGES')
  const a = s + key.length
  const b = SRC.indexOf(']', a)
  return new Function('return ' + SRC.slice(a, b + 1))()
}
function run(expr: string): Array<[string, any]> {
  const calls: Array<[string, any]> = []
  const uni = {
    switchTab: (o: any) => { calls.push(['switchTab', o]) },
    navigateTo: (o: any) => { calls.push(['navigateTo', o]) },
  }
  const setup = 'const TAB_BAR_PAGES = ' + JSON.stringify(tabBarLiteral()) + ';\n'
    + 'function goTab(url){' + fnBody('goTab') + '}\n'
    + 'function goPage(url){' + fnBody('goPage') + '}\n'
  new Function('uni', setup + 'return (' + expr + ')')(uni)
  return calls
}

describe('R76 首页宫格 tabBar 页导航 goPage→goTab 修复', () => {
  it('①pages.json 中 doc/contacts 双注册（pages + tabBar.list）', () => {
    for (const p of ['pages/doc/doc', 'pages/contacts/contacts']) {
      expect((PAGES.pages || []).some((x: any) => x.path === p)).toBe(true)
      expect((PAGES.tabBar?.list || []).some((x: any) => x.pagePath === p)).toBe(true)
    }
  })

  it('②script/style 逐字零改 + goTab/goPage 函数体零改（R540/R42 锁）', () => {
    expect(sha256(SCRIPT)).toBe(HEAD_SCRIPT)
    expect(sha256(STYLE)).toBe(HEAD_STYLE)
    expect(fnBody('goTab')).toContain('TAB_BAR_PAGES.includes(url)')
    expect(fnBody('goTab')).toContain('uni.switchTab({ url })')
    expect(fnBody('goPage')).toContain('uni.navigateTo({ url })')
    expect(SRC).toContain('const TAB_BAR_PAGES')
  })

  it('③指向非 tabBar 页的 goPage 调用逐字保留（R1 反向守卫）', () => {
    for (const [label, url] of [['消息', '/pages/message/message'], ['考勤', '/pages/attendance/attendance'], ['会议', '/pages/meeting/meeting'], ['日程', '/pages/calendar/calendar'], ['论坛', '/pages/bbs/bbs'], ['浏览', '/pages/browse/browse'], ['搜索', '/pages/search/search'], ['回收站', '/pages/recycle/recycle']] as const) {
      const line = cellLine(label)
      expect(handlerExprs(line).length).toBe(3)
      for (const e of handlerExprs(line)) expect(e).toBe("goPage('" + url + "')")
    }
  })

  it('④守卫锚点仍在且无硬锁 :235/:239 原文（Fail Loud 前置核实）', () => {
    const r540 = readFileSync(resolve(import.meta.dirname, '../R540.h5PressableKeyboard.contract.test.ts'), 'utf8')
    const r42 = readFileSync(resolve(import.meta.dirname, './R42.indexSections.contract.test.ts'), 'utf8')
    const r1 = readFileSync(resolve(import.meta.dirname, '../R1.mobileIA.contract.test.ts'), 'utf8')
    const r72 = readFileSync(resolve(import.meta.dirname, '../recycle/R72.recycleDocTab.contract.test.ts'), 'utf8')
    expect(r540).toContain('守卫：goTab 智能分发且 goPage 逐字零改')
    expect(r42).toContain('2026')
    expect(r1).toContain('tabBar')
    expect(r72).toContain('switchTab')
    for (const g of [r540, r42, r1, r72]) {
      expect(g).not.toContain('aria-label="文档" @tap="goPage')
      expect(g).not.toContain('aria-label="通讯录" @tap="goPage')
    }
  })

  it('⑤三点实证 N/A（纯前端导航修复零端点/字段/权限/id 域改动）', () => {
    expect(SRC).not.toContain('api.post')
    expect(SRC).not.toContain('fetch(')
    expect(SRC).toContain('function onQuickActionSelect')
    expect(SRC).toContain('async function loadNotices')
  })

  it('⑥【决定性】文档/通讯录宫格三事件走 goTab 且 URL 逐字、行为级 switchTab、全量无 tabBar 页 goPage', () => {
    for (const [label, url] of [['文档', '/pages/doc/doc'], ['通讯录', '/pages/contacts/contacts']] as const) {
      const line = cellLine(label)
      const exprs = handlerExprs(line)
      expect(exprs.length).toBe(3)
      for (const e of exprs) {
        expect(e).toBe("goTab('" + url + "')")
        expect(line).not.toContain("goPage('" + url + "')")
      }
      for (const e of exprs) {
        const calls = run(e)
        expect(calls.length).toBe(1)
        expect(calls[0][0]).toBe('switchTab')
        expect(calls[0][1].url).toBe(url)
        expect(calls.some(c => c[0] === 'navigateTo')).toBe(false)
      }
    }
    for (const url of TABBAR) expect(SRC).not.toContain("goPage('" + url + "')")
  })
})
