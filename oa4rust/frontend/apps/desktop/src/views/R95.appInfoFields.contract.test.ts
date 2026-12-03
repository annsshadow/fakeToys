// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R95 应用管理页 appinfo 字段错配修复契约。
 * 后端 x_cms_appinfo 真列 alias/enabled（DDL 023:5-15），无 name/status。
 * 活断言：new Function 真执行过滤谓词、列 key 与 enabled 统计，旧实现必红。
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
const strict = () => (globalThis as any).__R95_STRICT__ !== false

function nonScriptSha(t: string): string {
  const n = t.replace(/\r\n?/g, '\n').trimEnd()
  const tpl = n.slice(n.indexOf('<template>'), n.indexOf('</template>') + '</template>'.length)
  const s = n.indexOf('<style')
  const style = s >= 0 ? n.slice(s) : ''
  return createHash('sha256').update(tpl + '\n' + style).digest('hex')
}

// 实现态基线：模板与 style 的 SHA，脚本 4 行变更不得触及两者。
const BASE_NON_SCRIPT_SHA = '89120b84648136dcb3327bd9aaae044ca0176b39d5a8bf647832a87f9b9a9104'

describe('R95 应用管理页 appinfo 真列 alias/enabled 字段错配修复', () => {
  it('搜索过滤用 a.alias，真字段应用命中、错字段兜底拒绝', () => {
    if (!strict()) return
    const text = src()
    const line = text.match(/items\.value = kw \? all\.filter\([^\n]+/)?.[0] ?? ''
    expect(line, '过滤谓词必须读 a.alias').toContain('a.alias')
    expect(line, '过滤谓词禁用错字段 a.name 兜底').not.toMatch(/a\.name\b/)
    const predicate = line.match(/all\.filter\(\(a\) => (.+)\) : all\s*$/)?.[1] ?? ''
    const run = new Function('a', 'kw', 'return ' + predicate) as (a: unknown, kw: string) => boolean
    const real = { alias: 'OrderCenter', name: undefined }
    const legacy = { name: 'OrderCenter', alias: undefined }
    expect(run(real, 'order'), '真 alias 应用必须被搜索命中').toBe(true)
    expect(run(legacy, 'order'), '仅 name 的错字段应用不得命中（禁兜底造假）').toBe(false)
  })

  it('应用名称列 key 改 alias，真值进列且不再读 name', () => {
    if (!strict()) return
    const text = src()
    const c0 = text.indexOf('const appInfoColumns')
    const colBlock = c0 >= 0 ? text.slice(c0, text.indexOf('const ', c0 + 1)) : ''
    expect(colBlock, '缺少应用名称列定义').toContain('label: \'应用名称\'')
    const nameCol = colBlock.match(/\{[^}]*label: \'应用名称\'[^}]*\}/)?.[0] ?? ''
    expect(nameCol, '应用名称列 key 必须为 alias').toContain("key: 'alias'")
    expect(nameCol, '应用名称列不得再用 name').not.toMatch(/key: 'name'/)
  })

  it('启用统计用 i.enabled 真布尔：enabled=false 计入已禁用，缺省视为启用', () => {
    if (!strict()) return
    const text = src()
    const s0 = text.indexOf('const stats = computed')
    const s1 = text.indexOf('\n])', s0)
    const body = s0 >= 0 && s1 > s0 ? text.slice(text.indexOf('[', s0) + 1, s1) : ''
    expect(body, '启用统计必须读 i.enabled').toContain('i.enabled')
    expect(body, '启用统计不得读错字段 i.status').not.toMatch(/i\.status\b/)
    const enabledExpr = body.match(/label: '已启用', value: ([^,]+),/)?.[1] ?? ''
    const disabledExpr = body.match(/label: '已禁用', value: ([^,]+),/)?.[1] ?? ''
    expect(enabledExpr).not.toBe('')
    expect(disabledExpr).not.toBe('')
    const runEnabled = new Function('items', 'return (' + enabledExpr + ')') as (items: { value: unknown[] }) => number
    const runDisabled = new Function('items', 'return (' + disabledExpr + ')') as (items: { value: unknown[] }) => number
    const items = { value: [
      { id: '1', alias: 'A', enabled: true },
      { id: '2', alias: 'B', enabled: false },
      { id: '3', alias: 'C', enabled: true },
      { id: '4', alias: 'D' },
    ] }
    expect(runEnabled(items), '已启用应按 enabled!==false 计为 3').toBe(3)
    expect(runDisabled(items), '已禁用应按 enabled===false 计为 1').toBe(1)
  })

  it('模板与 style 零改（SHA 反证），仅 script 四处最小变更', () => {
    if (!strict()) return
    expect(has(), 'AppInfoApp.vue 必须存在').toBe(true)
    expect(nonScriptSha(src()), '模板/style 不得改动').toBe(BASE_NON_SCRIPT_SHA)
    const text = src()
    expect(text).not.toMatch(/a\.name\b/)
    expect(text).not.toMatch(/i\.status\b/)
  })

  it('后端真列交叉核对：DDL x_cms_appinfo 有 alias/enabled 无 name/status', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const table = ddl.slice(ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_appinfo'), ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_categoryinfo'))
    expect(table, 'DDL 缺 alias 真列').toMatch(/\balias\s+VARCHAR/)
    expect(table, 'DDL 缺 enabled 真列').toMatch(/\benabled\s+BOOLEAN/)
    expect(table, 'DDL 不应有 name 列').not.toMatch(/^\s*name\s+/m)
    expect(table, 'DDL 不应有 status 列').not.toMatch(/^\s*status\s+/m)
  })
})
