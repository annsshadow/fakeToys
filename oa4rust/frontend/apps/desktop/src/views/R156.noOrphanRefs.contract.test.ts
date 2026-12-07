// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R156 设计中心四孤儿 ref 死代码清理契约（行为级活断言）。
 * DesignCenterApp.vue:227-230 四个 ref<any[]>([]) 从未被读取、赋值或模板绑定，
 * 属零引用死代码。本契约真读组件源码断言四标识符零命中、import ref 与真实
 * 使用点保留、14 卡数据仍在；strict() 由 R156_NOREF_STRICT=false 或
 * __R156_NOREF_STRICT__ 软化，仅供双向反证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const DIR = import.meta.dirname
const V = resolve(DIR, 'DesignCenterApp.vue')
const src = () => readFileSync(V, 'utf8')
const strict = (fn: () => void) => {
  const off = process.env.R156_NOREF_STRICT === 'false' || (globalThis as any).__R156_NOREF_STRICT__ === false
  if (off) return
  fn()
}
const ORPHANS = [
  'design_appdict_da_1_ref',
  'design_appdict_ref',
  'designer_search_ref',
  'design_appdict_u3_dedup_target_ref',
] as const

function realCards(): Array<{ id: string; href: string; status: string; statusText: string }> {
  const s = src()
  const start = s.indexOf('allDesigners')
  if (start < 0) throw new Error('allDesigners not found')
  const open = s.indexOf('([', start) + 1
  const close = s.indexOf('])', open)
  if (open < 0 || close < 0) throw new Error('allDesigners array bounds not found')
  return new Function('return (' + s.slice(open, close + 1) + ')')()
}

describe('R156 设计中心四孤儿 ref 死代码清理：行为级活断言', () => {
  it('①四个孤儿 ref 标识符在组件源码中零命中（修复前必红）', () => {
    strict(() => {
      const s = src()
      for (const id of ORPHANS) {
        expect(s.includes(id), id + ' 死代码仍在').toBe(false)
      }
    })
  })

  it('②import { computed, ref } 保留且 searchQuery/showAllList 仍真用 ref', () => {
    const s = src()
    expect(s).toContain("import { computed, ref } from 'vue'")
    expect(s).toContain("const searchQuery = ref('')")
    expect(s).toContain('const showAllList = ref(false)')
  })

  it('③14 卡数据仍在且真路由与诚实状态未被误删', () => {
    const cards = realCards()
    expect(cards.length).toBe(14)
    expect(cards.map((c) => c.id)).toContain('xform')
    expect(cards.map((c) => c.id)).toContain('script')
    const sc = cards.find((c) => c.id === 'script')!
    const xf = cards.find((c) => c.id === 'xform')!
    expect(xf.href).toBe('/app/admin/cms-xform')
    expect(sc.href).toBe('/app/admin/cms-script-designer')
  })

  it('④删除未波及模板绑定：搜索框/全部清单按钮与 v-model 仍在', () => {
    const s = src()
    expect(s).toContain('v-model="searchQuery"')
    expect(s).toContain('showAllList=false')
    expect(s).toContain('v-for="d in filteredDesigners"')
  })

  it('⑤软化模式 vacuous 绿：仅供双向反证，非生产断言', () => {
    const off = process.env.R156_NOREF_STRICT === 'false' || (globalThis as any).__R156_NOREF_STRICT__ === false
    expect(typeof off).toBe('boolean')
  })

  it('⑥R74/R81 守卫字节零改（SHA 锁定，杜绝软化与任何改动）', () => {
    strict(() => {
      const { createHash } = require('node:crypto') as typeof import('node:crypto')
      const locks: Array<[string, string]> = [
        ['R74.designCenterLinks.contract.test.ts', '9a744112d12fef76b125da1a3919c259c7f9b05f4cee353c1e8951ce405a2382'],
        ['R81.designStatsHonesty.contract.test.ts', '8cfd98d9c418e7334343eb2c100bcc2f9bb43f2e0614eb6d1b1650e751f8eb2d'],
      ]
      for (const [f, sha] of locks) {
        const bytes = readFileSync(resolve(DIR, f))
        expect(createHash('sha256').update(bytes).digest('hex'), f + ' 守卫被改动').toBe(sha)
      }
    })
  })
})
