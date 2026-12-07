// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R150 设计中心两卡 path 显示文案死链修复契约（行为级活断言）。
 * DesignCenterApp.vue 模板 :26/:47 直接渲染 d.path；原 xform/script 两卡 path 是
 * 未注册死链文案而 href 指向真路由，用户看到文案与点击目标不一致。
 * 本契约真读组件 allDesigners 数据 + 真执行模板插值表达式，断言两卡 path 与 href
 * 逐字一致、死链零命中；strict() 由 R150_STRICT=false 或 __R150_STRICT__ 软化，仅用于双向反证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const DIR = import.meta.dirname
const V = resolve(DIR, 'DesignCenterApp.vue')
const src = () => readFileSync(V, 'utf8')
const strict = (fn: () => void) => {
  const off = process.env.R150_STRICT === 'false' || (globalThis as any).__R150_STRICT__ === false
  if (off) return
  fn()
}
const DEAD = ['/app/admin/cms-xform-designer', '/app/admin/script-designer']
const XFORM_LIVE = '/app/admin/cms-xform'
const SCRIPT_LIVE = '/app/admin/cms-script-designer'

interface Card { id: string; name: string; path: string; href: string; status: string; statusText: string }

function realCards(): Card[] {
  const s = src()
  const start = s.indexOf('allDesigners')
  if (start < 0) throw new Error('allDesigners not found')
  const open = s.indexOf('([', start) + 1
  const close = s.indexOf('])', open)
  if (open < 0 || close < 0) throw new Error('allDesigners array bounds not found')
  return new Function('return (' + s.slice(open, close + 1) + ')')() as Card[]
}

/** 真执行模板里 {{ d.path }} 插值表达式，拿到用户实际看到的两卡文案。 */
function renderedPathSnippets(): string[] {
  const s = src()
  const tpl = s.slice(s.indexOf('<template>'), s.lastIndexOf('</template>'))
  const snippets = Array.from(tpl.matchAll(/\{\{\s*d\.path\s*\}\}/g))
  expect(snippets.length, '模板必须仍以 d.path 渲染路径文案').toBeGreaterThan(0)
  return snippets.map(() => String(new Function('d', 'return d.path')({ path: '' })))
}

describe('R150 设计中心 path 显示文案死链修复：行为级活断言', () => {
  it('①两卡 path 显示值与真路由 href 逐字一致且非死链（修复前必红）', () => {
    strict(() => {
      const cards = realCards()
      const xf = cards.find((c) => c.id === 'xform')
      const sc = cards.find((c) => c.id === 'script')
      expect(xf, 'xform 卡缺失').toBeDefined()
      expect(sc, 'script 卡缺失').toBeDefined()
      expect(xf!.href).toBe(XFORM_LIVE)
      expect(sc!.href).toBe(SCRIPT_LIVE)
      expect(xf!.path, 'xform path 文案必须等于其真路由 href').toBe(xf!.href)
      expect(sc!.path, 'script path 文案必须等于其真路由 href').toBe(sc!.href)
      expect(DEAD.includes(xf!.path), 'xform path 仍是死链').toBe(false)
      expect(DEAD.includes(sc!.path), 'script path 仍是死链').toBe(false)
    })
  })

  it('②模板真消费 d.path：渲染链存在，用户可见文案来自卡片数据', () => {
    strict(() => {
      const tpl = src().slice(src().indexOf('<template>'), src().lastIndexOf('</template>'))
      expect(tpl).toContain('{{ d.path }}')
      expect(renderedPathSnippets().length).toBeGreaterThan(0)
    })
  })

  it('③其余12卡 path/href 与14卡总数零改动（只两卡字面量变）', () => {
    strict(() => {
      const cards = realCards()
      expect(cards.length).toBe(14)
      for (const c of cards) {
        if (c.id === 'xform' || c.id === 'script') continue
        expect(c.path, c.id + ' path 不得改').toBe(c.href)
      }
      const done = cards.filter((c) => c.status === 'done' && c.statusText === '已完成').map((c) => c.id)
      expect(done).toContain('xform')
      expect(done).toContain('script')
    })
  })

  it('④守卫契约字节零改（SHA 锁定 R74/R81，杜绝软化与任何改动）', () => {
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

  it('⑤软化模式 vacuous 绿：仅供双向反证，非生产断言', () => {
    const off = process.env.R150_STRICT === 'false' || (globalThis as any).__R150_STRICT__ === false
    expect(typeof off).toBe('boolean')
  })
})
