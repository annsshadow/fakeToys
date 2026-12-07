// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R132 契约：FileInfoApp 整页 camelCase 假键修复。
 * 后端 GET /api/fileinfo/list/all 经 list_from_table_filtered_legacy 走 SELECT * + row_to_json
 * 按真实 snake_case 列名保真返回 original_name/doc_id/content_type。
 * 行为级：真执行模板文件名/文档列插值与 fileIcon/docMeta 的取值逻辑，
 * 喂后端真形状必须显示真值，且 camelCase 旧键兼容兜底保留。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'FileInfoApp.vue'), 'utf8')
const template = src.slice(src.indexOf('<template>'), src.lastIndexOf('</template>'))
const script = src.slice(src.indexOf('<script'))
const DASH = '-'

const nameLine = template.split('\n').find((l) => l.includes('未知文件') && l.includes('{{'))
if (!nameLine) throw new Error('未找到文件名插值行')
const nameExpr = nameLine.match(/\{\{\s*([\s\S]*?)\s*\}\}/)?.[1]?.trim()
if (!nameExpr) throw new Error('未找到文件名插值表达式')
const renderName = (f: Record<string, unknown>): string =>
  new Function('f', 'return (' + nameExpr + ')')(f) as string

const docLine = template.split('\n').find((l) => l.includes('col-doc') && l.includes('{{'))
if (!docLine) throw new Error('未找到文档列插值行')
const docExpr = docLine.match(/\{\{([^}]+)\}\}/)?.[1]?.trim()
if (!docExpr) throw new Error('未找到文档列插值表达式')
const renderDoc = (f: Record<string, unknown>): string =>
  new Function('f', 'return (' + docExpr + ')')(f) as string

const iconAt = script.indexOf('function fileIcon(')
const iconEnd = script.indexOf('\n}', iconAt)
if (iconAt < 0 || iconEnd < 0) throw new Error('未找到 fileIcon 函数')
const iconBody = script.slice(script.indexOf('{', iconAt) + 1, iconEnd)
const evalIcon = (f: Record<string, unknown>): string =>
  new Function('f', iconBody)(f) as string

const metaAt = script.indexOf('async function docMeta(')
const metaEnd = script.indexOf('\n}', metaAt)
if (metaAt < 0 || metaEnd < 0) throw new Error('未找到 docMeta 函数')
const metaBody = script.slice(metaAt, metaEnd)
const docIdExpr = metaBody.match(/const docId = ([^\n]+)/)?.[1]?.trim()
if (!docIdExpr) throw new Error('未找到 docMeta 的 docId 表达式')
const evalDocId = (f: Record<string, unknown>, promptValue: string): string =>
  new Function('f', 'prompt', 'return (' + docIdExpr + ')')(f, () => promptValue) as string

describe('R132 FileInfoApp snake_case 真列修复契约', () => {
  it('后端真形状 original_name 显示真文件名（未修复必 RED）', () => {
    expect(renderName({ id: 'f1', original_name: '报告.pdf' })).toBe('报告.pdf')
  })

  it('后端真形状 doc_id 显示真文档列（未修复必 RED）', () => {
    expect(renderDoc({ id: 'f1', doc_id: 'doc.r132/01' })).toBe('doc.r132/01')
  })

  it('后端真形状 content_type 决定 MIME 图标（未修复必 RED）', () => {
    expect(evalIcon({ content_type: 'application/pdf' })).toBe('📕')
    expect(evalIcon({ content_type: 'image/png' })).toBe('🖼️')
  })

  it('元数据按钮取 doc_id 真值不再弹 prompt 手输（未修复必 RED）', () => {
    expect(evalDocId({ doc_id: 'doc.r132/01' }, 'should-not-be-used')).toBe('doc.r132/01')
  })

  it('camelCase 旧键兼容兜底保留', () => {
    expect(renderName({ fileName: '旧文件名' })).toBe('旧文件名')
    expect(renderName({ name: '旧名称' })).toBe('旧名称')
    expect(renderDoc({ documentId: 'old-doc' })).toBe('old-doc')
    expect(renderDoc({ docId: 'old-doc2' })).toBe('old-doc2')
    expect(evalIcon({ mimeType: 'application/pdf' })).toBe('📕')
    expect(evalDocId({ documentId: 'old-doc' }, 'p')).toBe('old-doc')
    expect(evalDocId({ docId: 'old-doc2' }, 'p')).toBe('old-doc2')
  })

  it('空形状仍显示破折号兜底', () => {
    expect(renderName({})).toBe('未知文件')
    expect(renderDoc({})).toBe(DASH)
    expect(evalIcon({})).toBe('📄')
    expect(evalDocId({}, 'fallback-doc')).toBe('fallback-doc')
  })

  it('FileInfo 类型补 snake_case 可选字段且不用 any', () => {
    const at = script.indexOf('type FileInfo = {')
    const block = script.slice(at, script.indexOf('\n}', at) + 2)
    expect(block).toContain('original_name?: string')
    expect(block).toContain('doc_id?: string')
    expect(block).toContain('content_type?: string')
    expect(block).not.toMatch(/:\s*any\b/)
  })

  it('读路径与旧键兜底未被删除', () => {
    expect(script).toContain('/api/fileinfo/list/all')
    expect(nameExpr).toContain('f.fileName')
    expect(nameExpr).toContain('f.name')
    expect(docExpr).toContain('f.documentId')
    expect(docExpr).toContain('f.docId')
    expect(iconBody).toContain('f.mimeType')
    expect(docIdExpr).toContain('f.documentId')
    expect(docIdExpr).toContain('f.docId')
  })
})
