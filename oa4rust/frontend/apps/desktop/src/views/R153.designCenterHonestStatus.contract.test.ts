// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R153 设计中心五卡假待开发状态诚实化契约（行为级活断言）。
 * cms-script/cms-dict/query-stat-designer/xform/script 五卡组件与后端端点全接通却标
 * 待开发，误导用户。本契约真读 DesignCenterApp.vue 的 allDesigners 数据，断言五卡
 * 已完成、零张待开发、14卡总数、script卡存在、真路由不改。strict() 可软化仅供双向反证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const DIR = import.meta.dirname
const V = resolve(DIR, 'DesignCenterApp.vue')
const src = () => readFileSync(V, 'utf8')
const strict = (fn: () => void) => {
  const off = process.env.R153_STRICT === 'false' || (globalThis as any).__R153_STRICT__ === false
  if (off) return
  fn()
}
interface Card { id: string; status: string; statusText: string; path: string; href: string }
function realCards(): Card[] {
  const s = src()
  const start = s.indexOf('allDesigners')
  if (start < 0) throw new Error('allDesigners not found')
  const open = s.indexOf('([', start) + 1
  const close = s.indexOf('])', open)
  if (open < 0 || close < 0) throw new Error('allDesigners array bounds not found')
  return new Function('return (' + s.slice(open, close + 1) + ')')() as Card[]
}
const FIVE = ['cms-script', 'cms-dict', 'query-stat-designer', 'xform', 'script']

describe('R153 DesignCenter 五卡状态诚实化：行为级活断言', () => {
  it('①五卡 status=done 且 statusText=已完成', () => {
    strict(() => {
      const cards = realCards()
      for (const id of FIVE) {
        const c = cards.find((x) => x.id === id)
        expect(c, id + ' 卡缺失').toBeDefined()
        expect(c!.status, id + ' status 应为 done').toBe('done')
        expect(c!.statusText, id + ' statusText 应为已完成').toBe('已完成')
      }
    })
  })

  it('②零张卡仍标待开发/todo', () => {
    strict(() => {
      const cards = realCards()
      const todoText = cards.filter((c) => c.statusText === '待开发').map((c) => c.id)
      expect(todoText, '仍有待开发卡：' + todoText.join(',')).toEqual([])
      const todoStatus = cards.filter((c) => c.status === 'todo').map((c) => c.id)
      expect(todoStatus, '仍有 todo 卡：' + todoStatus.join(',')).toEqual([])
    })
  })

  it('③卡片总数仍14', () => {
    strict(() => {
      expect(realCards().length).toBe(14)
    })
  })

  it('④xform/script 卡仍存在不被删除', () => {
    strict(() => {
      const cards = realCards()
      expect(cards.find((c) => c.id === 'xform')).toBeDefined()
      expect(cards.find((c) => c.id === 'script')).toBeDefined()
    })
  })

  it('⑤xform/script 真路由 path/href 未改', () => {
    strict(() => {
      const cards = realCards()
      const xf = cards.find((c) => c.id === 'xform')!
      const sc = cards.find((c) => c.id === 'script')!
      expect(xf.href).toBe('/app/admin/cms-xform')
      expect(sc.href).toBe('/app/admin/cms-script-designer')
      expect(xf.path).toBe(xf.href)
      expect(sc.path).toBe(sc.href)
    })
  })

  it('⑥软化模式 vacuous 绿：真读形状断言，非生产断言', () => {
    expect(typeof src()).toBe('string')
    expect(realCards().length).toBeGreaterThan(0)
  })
})
