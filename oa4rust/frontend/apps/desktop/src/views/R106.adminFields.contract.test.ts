// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R106 管理页字段错配修复契约。
 * 后端 x_cms_data_document 真列 create_time（DDL 023:211-223），document_filter_paging_manager_u3 SELECT * 保真返回，无 createdAt 键；
 * 后端 x_cms_categoryinfo 真列 ext_content（DDL 023:17-28），无 desc/description 列。
 * 活断言：从源码提取模板插槽表达式并用 new Function 真实求值，真列值必须进列、旧字段缺位不得显示破折号。
 * STRICT=false 仅用于双向反证软化，默认 true 为硬契约。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW_DIR = import.meta.dirname
const DOC_VIEW = resolve(VIEW_DIR, 'DocumentApp.vue')
const CAT_VIEW = resolve(VIEW_DIR, 'CategoryApp.vue')
const DDL = resolve(VIEW_DIR, '../../../../../backend/migrations/023_create_cms_assemble_tables.sql')
const docSrc = () => (existsSync(DOC_VIEW) ? readFileSync(DOC_VIEW, 'utf8') : '')
const catSrc = () => (existsSync(CAT_VIEW) ? readFileSync(CAT_VIEW, 'utf8') : '')
const strict = () => (globalThis as any).__R106_STRICT__ !== false

function slotExpr(text: string, slotName: string): string {
  const at = text.indexOf('#cell-' + slotName)
  if (at < 0) return ''
  const end = text.indexOf('</template>', at)
  const block = text.slice(at, end > at ? end : at + 400)
  return block.match(/\{\{\s*([\s\S]+?)\s*\}\}/)?.[1]?.trim() ?? ''
}
function evalExpr(expr: string, row: Record<string, unknown>): string {
  if (!expr) return ''
  return String(new Function('item', 'row', 'return (' + expr + ');')(row, row))
}

describe('R106 管理页字段错配修复（文档创建时间 / 分类描述）', () => {
  it('文档创建时间列读真列 create_time，后端无 createdAt 仍显示真值', () => {
    if (!strict()) return
    const expr = slotExpr(docSrc(), 'createdAt')
    expect(expr, 'cell-createdAt 插槽必须兜底 create_time').toContain('create_time')
    const backendRow = { id: 'd1', title: 'R330SLOTS_1795286985016', status: 'draft', create_time: '2026-01-02 03:04:05' }
    expect((backendRow as any).createdAt, '后端不返 createdAt').toBeUndefined()
    expect(evalExpr(expr, backendRow), '真列 create_time 值必须进创建时间列').toBe('2026-01-02 03:04:05')
  })

  it('分类描述列读真列 ext_content，后端无 desc/description 仍显示真值', () => {
    if (!strict()) return
    const expr = slotExpr(catSrc(), 'desc')
    expect(expr, 'cell-desc 插槽必须兜底 ext_content').toContain('ext_content')
    const backendRow = { id: 'c1', name: '草稿', ext_content: '真实分类描述' }
    expect((backendRow as any).desc, '后端不返 desc').toBeUndefined()
    expect((backendRow as any).description, '后端不返 description').toBeUndefined()
    expect(evalExpr(expr, backendRow), '真列 ext_content 值必须进描述列').toBe('真实分类描述')
  })

  it('后端真列交叉核对：DDL 有 create_time/ext_content 无 createdAt/desc', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const docTable = ddl.slice(ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_data_document'), ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_data_document_field'))
    expect(docTable, 'DDL 文档表缺 create_time 真列').toMatch(/\bcreate_time\s+TIMESTAMP/)
    expect(docTable, 'DDL 文档表不应有 createdAt 列').not.toMatch(/^\s*createdAt\s+/m)
    const catTable = ddl.slice(ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_categoryinfo'), ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_comment'))
    expect(catTable, 'DDL 分类表缺 ext_content 真列').toMatch(/\bext_content\s+TEXT/)
    expect(catTable, 'DDL 分类表不应有 desc 列').not.toMatch(/^\s*desc\s+/m)
    expect(catTable, 'DDL 分类表不应有 description 列').not.toMatch(/^\s*description\s+/m)
  })

  it('分类搜索过滤谓词同步读 ext_content', () => {
    if (!strict()) return
    const text = catSrc()
    const filterArr = text.match(/\[c\.name[^\]]*\]/)?.[0] ?? ''
    expect(filterArr, '过滤谓词数组必须含 c.ext_content').toContain('c.ext_content')
  })

  it('不回归：旧别名兜底 createdAt/description/alias 全保留', () => {
    const docExpr = slotExpr(docSrc(), 'createdAt')
    const catExpr = slotExpr(catSrc(), 'desc')
    expect(docExpr, '文档插槽须保留旧 createdAt 兜底').toContain('createdAt')
    expect(catExpr, '分类插槽须保留旧 alias 兜底').toContain('alias')
    expect(catExpr, '分类插槽须保留旧 description 兜底').toContain('description')
  })
})
