// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R504 回收站「来源」列按 referenceType 显示对象类型契约。
 * 后端 GET /recycle/list（file_assemble_control/src/lib.rs recycle_list）对文档域行固定回
 * referenceType='document'，文件域行回 FILE_FILE.reference_type（DDL 008 默认 'file'）。
 * 改前来源列由 itemType（是否已软删）推导，文件与文档都显示「已删除项目」，用户无法分辨类型。
 * 活断言：从源码抽出映射与两个函数真执行；反证：把映射改成恒返回「已删除项目」必失守；
 * 并断言 itemType 仍被 typeFilter 使用，防止为改显示而删筛选逻辑。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW = resolve(import.meta.dirname, '../views/RecycleApp.vue')
const src = () => readFileSync(VIEW, 'utf8')

function labelsBody(t: string): string {
  return t.match(/const REFERENCE_TYPE_LABELS[^=]*=\s*(\{[^}]*\})/)?.[1] ?? ''
}

function keyBody(t: string): string {
  return t.match(/function referenceTypeKey\([^)]*\)[^{]*\{([\s\S]*?)\n\}/)?.[1] ?? ''
}

function labelBody(t: string): string {
  return t.match(/function referenceTypeLabel\([^)]*\)[^{]*\{([\s\S]*?)\n\}/)?.[1] ?? ''
}

/** 用被测源码里的映射与函数体拼出可执行实现；源码被改坏时断言失败而不是静默通过。 */
function labelFn(t: string): (item: any) => string {
  const labels = labelsBody(t)
  expect(labels, '映射表 REFERENCE_TYPE_LABELS 须可定位').not.toBe('')
  const body =
    'const REFERENCE_TYPE_LABELS = ' + labels + ';\n' +
    'function referenceTypeKey(item) {' + keyBody(t) + '}\n' +
    'function referenceTypeLabel(item) {' + labelBody(t) + '}\n' +
    'return referenceTypeLabel(item)'
  return new Function('item', body) as (i: any) => string
}

describe('R504 回收站来源列按 referenceType 显示类型', () => {
  it('映射表含 document → 文档（正向）', () => {
    expect(labelFn(src())({ referenceType: 'document' })).toBe('文档')
  })

  it('文件域显示「文件」：file、空值回退；未知值显示 —', () => {
    const run = labelFn(src())
    expect(run({ referenceType: 'file' })).toBe('文件')
    expect(run({ referenceType: '' })).toBe('文件')
    expect(run({})).toBe('文件')
    expect(run({ referenceType: 'harmony' })).toBe('—')
  })

  it('模板接线：来源列用 referenceTypeLabel，行带 data-reference-type', () => {
    const t = src()
    expect(t).toContain('{{ referenceTypeLabel(item) }}')
    expect(t).toContain(':data-reference-type="referenceTypeKey(item)"')
    expect(t, '来源列不得再由 itemType 推导').not.toContain("itemType(item)==='deleted' ? '已删除项目'")
  })

  it('反证：映射改成恒返回「已删除项目」时正向断言必失守', () => {
    const t = src()
    const mutated = t.replace(/function referenceTypeLabel[\s\S]*?\n\}/, "function referenceTypeLabel(item: RecycleItem): string {\n  return '已删除项目'\n}")
    expect(mutated, '反证注入点须命中').not.toBe(t)
    expect(labelFn(mutated)({ referenceType: 'document' })).toBe('已删除项目')
    expect(() => expect(labelFn(mutated)({ referenceType: 'document' })).toBe('文档')).toThrow()
  })

  it('itemType 保留且仍驱动 typeFilter（不得为改显示删筛选）', () => {
    const t = src()
    expect(t).toMatch(/function itemType\(item: RecycleItem\)/)
    expect(t).toMatch(/typeFilter\.value === 'all' \|\| itemType\(item\) === typeFilter\.value/)
  })
})
