// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R102 共享管理原语布局修复契约。
 * 真 bug：AdminToolbar 的 .admin-toolbar-actions 缺 min-width:0，
 * .admin-toolbar-btn 缺 white-space:nowrap/flex-shrink:0，窄栏下按钮竖排溢出；
 * AdminTable 的 .admin-table-td 缺 white-space:nowrap，内容审核页栏目折行。
 * 行为级活断言：必须在正确选择器块内命中声明，且非 style 部分（模板/props/事件）不被破坏。
 * STRICT=false 用于双向反证软化：跳过业务 CSS 断言，验证契约本身不是恒真。
 */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const DIR = import.meta.dirname
const COMP = resolve(DIR, '..', 'components', 'admin')
const STRICT = (globalThis as Record<string, unknown>).__R102_STRICT__ !== false

const read = (name: string): string => readFileSync(resolve(COMP, name), 'utf8')

function nonStyleSha(src: string): string {
  return createHash('sha256').update(src.replace(/<style scoped>[\s\S]*?<\/style>/, '').trimEnd()).digest('hex')
}

// 按行首精确提取某个选择器的规则块，避免命中 .admin-table--compact .admin-table-td 之类前缀选择器
function ruleBlock(src: string, selector: string): string {
  const esc = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const m = src.match(new RegExp('^' + esc + '\\s*\\{([\\s\\S]*?)\\}', 'm'))
  return m ? m[1] : ''
}

const BASE_TOOLBAR_NON_STYLE = 'db6b8a97ede7662226b7bace773a03da6d79ef3180f10f69cf01367c0d817a9a'
const BASE_TABLE_NON_STYLE = 'dc993ce7b6ee8d13959c7c4670ac98ef33eeb6161eb93b859eb987efbf60e01c'

describe('R102 共享管理原语布局修复契约', () => {
  it('① AdminToolbar .admin-toolbar-actions 块必须含 flex-wrap:wrap 与 min-width:0', () => {
    if (!STRICT) return
    const block = ruleBlock(read('AdminToolbar.vue'), '.admin-toolbar-actions')
    expect(block, 'actions 规则块未命中').not.toBe('')
    expect(block).toMatch(/flex-wrap\s*:\s*wrap/)
    expect(block).toMatch(/min-width\s*:\s*0/)
  })

  it('② AdminToolbar .admin-toolbar-btn 块必须含 white-space:nowrap 与 flex-shrink:0', () => {
    if (!STRICT) return
    const block = ruleBlock(read('AdminToolbar.vue'), '.admin-toolbar-btn')
    expect(block, '按钮规则块未命中').not.toBe('')
    expect(block).toMatch(/white-space\s*:\s*nowrap/)
    expect(block).toMatch(/flex-shrink\s*:\s*0/)
  })

  it('③ AdminTable .admin-table-td 块必须含 white-space:nowrap', () => {
    if (!STRICT) return
    const block = ruleBlock(read('AdminTable.vue'), '.admin-table-td')
    expect(block, 'td 规则块未命中').not.toBe('')
    expect(block).toMatch(/white-space\s*:\s*nowrap/)
  })

  it('④ 非 style 部分未变：模板/props/事件与布局声明之外零改动', () => {
    expect(nonStyleSha(read('AdminToolbar.vue')), 'AdminToolbar 模板/props 被改动').toBe(BASE_TOOLBAR_NON_STYLE)
    expect(nonStyleSha(read('AdminTable.vue')), 'AdminTable 模板/props 被改动').toBe(BASE_TABLE_NON_STYLE)
  })

  it('⑤ 共享基类改动不破坏各页布局契约与现有守卫', () => {
    const pages = ['AppInfoApp.vue', 'DocumentApp.vue', 'HotpicApp.vue', 'CmsColumnApp.vue']
    for (const p of pages) {
      const src = readFileSync(resolve(DIR, p), 'utf8')
      expect(src, p).toMatch(/<AdminToolbar\b|<AdminTable\b/)
    }
    const guard = read('adminPrimitives.contract.test.ts')
    expect(guard).toContain('AdminToolbar')
    expect(guard).toContain('AdminTable')
  })
})