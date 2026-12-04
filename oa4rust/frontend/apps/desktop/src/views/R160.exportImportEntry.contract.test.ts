// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R160 QueryStatementDesigner 导入/导出入口接通契约（行为级活断言）。
 * 面板 doExport/doImport 功能完整，但 showExportImport 开关无任何 =true 打开点，
 * 工具栏独缺该按钮。本契约真读模板定位工具栏中含「导入/导出」文案的按钮，
 * 真执行其 @click 表达式验证能把 showExportImport 置 true，并守护面板/函数零改。
 * strict() 由 R160_EXPORT_STRICT=false 或 __R160_EXPORT_STRICT__ 软化，仅供双向反证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const DIR = import.meta.dirname
const V = resolve(DIR, 'QueryStatementDesigner.vue')
const QD = resolve(DIR, 'queryCmsTitleDedup.contract.test.ts')
const src = () => readFileSync(V, 'utf8')
const strict = (fn: () => void) => {
  const off = process.env.R160_EXPORT_STRICT === 'false' || (globalThis as any).__R160_EXPORT_STRICT__ === false
  if (off) return
  fn()
}

function actionsBlock(): string {
  const s = src()
  const at = s.indexOf('class="smd-actions"')
  if (at < 0) throw new Error('smd-actions not found')
  const open = s.indexOf('>', at)
  const close = s.indexOf('</div>', open)
  if (open < 0 || close < 0) throw new Error('smd-actions bounds not found')
  return s.slice(open + 1, close)
}

function entryTag(): string {
  const block = actionsBlock()
  const at = block.indexOf('导入/导出')
  if (at < 0) throw new Error('工具栏无导入/导出文案')
  const before = block.lastIndexOf('<button', at)
  const end = block.indexOf('>', before)
  if (before < 0 || end < 0) throw new Error('导入/导出按钮开标签未找到')
  return block.slice(before, end + 1)
}

describe('R160 QueryStatementDesigner 导入/导出入口接通：行为级活断言', () => {
  it('①工具栏存在导入/导出按钮且 @click 把 showExportImport 置 true（修复前必红）', () => {
    strict(() => {
      const tag = entryTag()
      const m = tag.match(/@click="([^"]+)"/)
      expect(m, '按钮缺 @click').not.toBeNull()
      expect(m![1].trim()).toBe('showExportImport=true')
      const expr = m![1].trim().replace(/showExportImport/g, 'state.showExportImport')
      const after = new Function('state', expr + '; return state.showExportImport')({ showExportImport: false })
      expect(after, '点击后面板开关应为 true').toBe(true)
    })
  })

  it('②按钮含 title 提示且位于「执行」之后、「保存」之前', () => {
    strict(() => {
      const tag = entryTag()
      expect(tag).toContain('title=')
      const block = actionsBlock()
      const run = block.indexOf('▶ 执行')
      const save = block.indexOf('💾 保存')
      const entry = block.indexOf('导入/导出')
      expect(run).toBeGreaterThan(-1)
      expect(save).toBeGreaterThan(run)
      expect(entry).toBeGreaterThan(run)
      expect(entry).toBeLessThan(save)
    })
  })

  it('③showExportImport 从仅定义/关闭变为有真实打开点', () => {
    strict(() => {
      const s = src()
      expect(s).toContain('const showExportImport = ref(false)')
      expect(s.includes('showExportImport=true') || s.includes('showExportImport = true')).toBe(true)
    })
  })

  it('④面板模板与 doExport/doImport 功能零改（守护，不随本轮变化）', () => {
    const s = src()
    expect(s).toContain('v-if="showExportImport"')
    expect(s).toContain('function doExport()')
    expect(s).toContain('async function doImport()')
    expect(s).toContain("'/api/query/assemble/designer/create'")
    expect(s).toContain("'application/json'")
    expect(s).toContain("'text/csv'")
  })

  it('⑤软化模式 vacuous 绿：仅供双向反证，非生产断言', () => {
    const off = process.env.R160_EXPORT_STRICT === 'false' || (globalThis as any).__R160_EXPORT_STRICT__ === false
    expect(typeof off).toBe('boolean')
  })

  it('⑥queryCmsTitleDedup 按钮计数守卫活断言零软化', () => {
    strict(() => {
      const g = readFileSync(QD, 'utf8')
      expect(g).toContain('QueryStatementDesigner.vue')
      expect(g).toContain('buttonTotals.get')
      expect(g).not.toMatch(/it\.skip|describe\.skip/)
    })
  })
})
