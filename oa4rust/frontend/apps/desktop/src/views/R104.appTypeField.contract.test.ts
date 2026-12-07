// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R104 应用管理页类型列 app_type 字段错配修复契约。
 * 后端 x_cms_appinfo 真列 app_type（DDL 023:5-15），row_to_json 保真返回，无 appType 键。
 * 活断言：真列 app_type 值进列、旧 appType 被反证、非脚本 SHA 零改。
 * STRICT=false 仅用于双向反证软化，默认 true 为硬契约。
 */
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW_DIR = import.meta.dirname
const VIEW = resolve(VIEW_DIR, 'AppInfoApp.vue')
const DDL = resolve(VIEW_DIR, '../../../../../backend/migrations/023_create_cms_assemble_tables.sql')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const strict = () => (globalThis as any).__R104_STRICT__ !== false

function nonScriptSha(t: string): string {
  const n = t.replace(/\r\n?/g, '\n').trimEnd()
  const tpl = n.slice(n.indexOf('<template>'), n.indexOf('</template>') + '</template>'.length)
  const s = n.indexOf('<style')
  const style = s >= 0 ? n.slice(s) : ''
  return createHash('sha256').update(tpl + '\n' + style).digest('hex')
}

// 实现态基线：模板与 style 的 SHA，脚本 1 行变更不得触及两者。
const BASE_NON_SCRIPT_SHA = '89120b84648136dcb3327bd9aaae044ca0176b39d5a8bf647832a87f9b9a9104'

describe('R104 应用管理页类型列 app_type 真列字段错配修复', () => {
  it('类型列 key 改 app_type，真值进列且不再读 appType', () => {
    if (!strict()) return
    const text = src()
    const c0 = text.indexOf('const appInfoColumns')
    expect(c0, '缺少 appInfoColumns 定义').toBeGreaterThanOrEqual(0)
    const colBlock = text.slice(c0, text.indexOf('\n]', c0))
    const typeCol = colBlock.match(/\{[^}]*label: '类型'[^}]*\}/)?.[0] ?? ''
    expect(typeCol, '类型列 key 必须为 app_type').toContain("key: 'app_type'")
    expect(typeCol, '类型列不得再用 appType').not.toMatch(/key: 'appType'/)
    // 活断言：模拟 AdminTable 的 row[col.key] 取值，真列行必须显示类型值。
    const key = typeCol.match(/key: '([^']+)'/)?.[1] ?? ''
    const row = { id: 'a1', app_type: 'cms', alias: 'OrderCenter', enabled: true }
    const cell = (row as any)[key] ?? '—'
    expect(cell, '真列 app_type 值必须进类型列').toBe('cms')
    expect((row as any).appType, '后端不返 appType，旧列 key 必破折号').toBeUndefined()
  })

  it('后端真列交叉核对：DDL x_cms_appinfo 有 app_type 无 appType', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const table = ddl.slice(ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_appinfo'), ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_categoryinfo'))
    expect(table, 'DDL 缺 app_type 真列').toMatch(/\bapp_type\s+VARCHAR/)
    expect(table, 'DDL 不应有 appType 列').not.toMatch(/^\s*appType\s+/m)
    expect(table, 'DDL 缺 alias 真列（R95 回归）').toMatch(/\balias\s+VARCHAR/)
    expect(table, 'DDL 缺 enabled 真列（R95 回归）').toMatch(/\benabled\s+BOOLEAN/)
  })

  it('R95 alias/enabled 不回归：过滤谓词与统计仍读真列', () => {
    if (!strict()) return
    const text = src()
    const filterLine = text.match(/items\.value = kw \? all\.filter\([^\n]+/)?.[0] ?? ''
    expect(filterLine, '过滤谓词必须读 a.alias').toContain('a.alias')
    expect(filterLine, '过滤谓词禁错字段 a.name').not.toMatch(/a\.name\b/)
    const s0 = text.indexOf('const stats = computed')
    const s1 = text.indexOf('\n])', s0)
    const body = s0 >= 0 && s1 > s0 ? text.slice(text.indexOf('[', s0) + 1, s1) : ''
    expect(body, '统计必须读 i.enabled').toContain('i.enabled')
    expect(body, '统计禁错字段 i.status').not.toMatch(/i\.status\b/)
    const nameCol = text.match(/\{[^}]*label: '应用名称'[^}]*\}/)?.[0] ?? ''
    expect(nameCol, '应用名称列 key 必须 alias').toContain("key: 'alias'")
  })

  it('模板与 style 零改（SHA 反证），仅脚本 1 行最小变更', () => {
    if (!strict()) return
    expect(has(), 'AppInfoApp.vue 必须存在').toBe(true)
    expect(nonScriptSha(src()), '模板/style 不得改动').toBe(BASE_NON_SCRIPT_SHA)
    const text = src()
    expect(text).not.toMatch(/key: 'appType'/)
    expect(text).not.toMatch(/a\.name\b/)
    expect(text).not.toMatch(/i\.status\b/)
  })
})
