// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R97 回收站 deleted 布尔字段错配修复契约。
 * 后端 GET /recycle/list 只返 deletedAt 字符串（lib.rs:3997-4047），DDL 008 FILE_FILE 无 deleted 布尔列。
 * 活断言：new Function 真执行统计谓词、itemType 与类型筛选，旧 item.deleted 实现必红。
 * STRICT=false 仅用于双向反证软化，默认 true 为硬契约。
 */
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW_DIR = import.meta.dirname
const VIEW = resolve(VIEW_DIR, 'RecycleApp.vue')
const DDL = resolve(VIEW_DIR, '../../../../../backend/migrations/008_file_tables.sql')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const strict = () => (globalThis as any).__R97_STRICT__ !== false

/** 剥掉行注释与 HTML 注释：契约断言只能命中真实代码，注释里留字面量不算数（t66）。 */
function stripComments(t: string): string {
  return t.replace(/<!--[\s\S]*?-->/g, '').replace(/^\s*\/\/.*$/gm, '')
}

function styleSha(t: string): string {
  const n = t.replace(/\r\n?/g, '\n').trimEnd()
  const s = n.indexOf('<style')
  return createHash('sha256').update(s >= 0 ? n.slice(s) : '').digest('hex')
}

// 实现态基线：style 的 SHA，script 与统计卡派生改动不得触及 style。
const BASE_STYLE_SHA = '2b14a751b3b63cb76bd7b9ca39591d79f24ac7d40531e7b57e563c5a04887bbe' // 基线更新原因：t7 R2 胶囊化删除 .btn-sm 死样式并保留 .btn-primary/.btn-danger 基线，deletedAt 谓词活断言零软化

function itemTypeBody(text: string): string {
  return text.match(/function itemType\(item: RecycleItem\)[^{]*\{([\s\S]*?)\n\}/)?.[1] ?? ''
}

describe('R97 回收站 deletedAt 派生删除判定修复', () => {
  it('后端真列交叉核对：DDL FILE_FILE 有 deleted_at 无 deleted 布尔列', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS FILE_FILE (')
    expect(s, 'DDL 缺 FILE_FILE 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 deleted_at 真列').toMatch(/\bdeleted_at\s+TIMESTAMP/)
    expect(table, 'DDL 不应有 deleted BOOLEAN 列').not.toMatch(/\bdeleted\s+BOOLEAN/)
    expect(table, 'DDL 不应有裸 deleted 列').not.toMatch(/^\s+deleted\s+[A-Z]/m)
  })

  it('已删除统计由 deletedAt 派生，不为 bool 缺失恒 0', () => {
    if (!strict()) return
    const text = src()
    const line = text.match(/color:var\(--color-error\)">\{\{ (.+?) \}\}<\/div>/)?.[1] ?? ''
    expect(line, '已删除统计表达式须可定位').not.toBe('')
    expect(line, '统计须读 deletedAt').toContain('deletedAt')
    expect(line, '统计不得再读 bool 字段 i.deleted').not.toMatch(/\bi\.deleted\b/)
    const pred = line.match(/filter\(([^)]+)\)/)?.[1] ?? ''
    expect(pred, 'filter 谓词须可定位').not.toBe('')
    const fn = new Function('return (' + pred + ')')() as (i: any) => boolean
    const rows = [
      { id: '1', deletedAt: '2026-01-01 10:00:00' },
      { id: '2', deletedAt: '' },
      { id: '3', deleteTime: '2026-01-02 11:00:00' },
      { id: '4' },
    ]
    expect(rows.filter((r) => fn(r)).length, 'deletedAt/deleteTime 非空计 2 条').toBe(2)
  })

  it('itemType 由 deletedAt 派生，deleted 布尔真值不得伪造已删除', () => {
    if (!strict()) return
    const text = src()
    const body = itemTypeBody(text)
    expect(body, 'itemType 函数体须可定位').not.toBe('')
    expect(body, 'itemType 须读 deletedAt').toContain('deletedAt')
    expect(body, 'itemType 不得再读 bool 字段 item.deleted').not.toMatch(/\bitem\.deleted\b/)
    const run = new Function('item', body) as (item: any) => string
    expect(run({ deletedAt: '2026-01-01' }), 'deletedAt 非空判已删除').toBe('deleted')
    expect(run({ deleteTime: '2026-01-02' }), 'deleteTime 兜底判已删除').toBe('deleted')
    expect(run({ deletedAt: '' }), 'deletedAt 空判待恢复').toBe('active')
    expect(run({ deleted: true }), '仅 bool 真值不得伪造已删除').toBe('active')
  })

  it('类型筛选已删除能列出全部真实回收项（经 itemType 派生）', () => {
    if (!strict()) return
    const text = src()
    const itemType = new Function('item', itemTypeBody(text)) as (item: any) => string
    const matchExpr = text.match(/const matchType = ([^\n]+)/)?.[1] ?? ''
    expect(matchExpr, '类型筛选谓词须可定位').not.toBe('')
    const run = new Function('item', 'typeFilter', 'itemType', 'return (' + matchExpr + ')') as (i: any, f: any, fn: any) => boolean
    const rows = [
      { id: '1', deletedAt: '2026-01-01' },
      { id: '2', deleteTime: '2026-01-02' },
      { id: '3', deletedAt: '2026-01-03' },
    ]
    const typeFilter = { value: 'deleted' }
    expect(rows.filter((r) => run(r, typeFilter, itemType)).length, '已删除筛选须列出 3 条真实回收项').toBe(3)
  })

  it('style 零改且筛选控件与列表来源列锚点保留，bool 字段读取清零', () => {
    if (!strict()) return
    expect(has(), 'RecycleApp.vue 必须存在').toBe(true)
    expect(styleSha(src()), 'style 不得改动').toBe(BASE_STYLE_SHA)
    const styleText = src().slice(src().indexOf('<style'))
    expect(styleText, '胶囊化后不得残留 .btn-sm 死样式').not.toMatch(/\.btn-sm[^{]*\{/)
    expect(styleText, 'R474 btn-primary 基线须保留').toContain('.btn-primary{padding:8px 20px;background:var(--brand)')
    const text = src()
    expect(text, '筛选控件三态保留').toContain('value="deleted"')
    expect(text, '筛选控件待恢复态保留').toContain('value="active"')
    // 来源列断言必须落在真实代码上：先剥注释，注释里的字面量不再能养活契约（t66）。
    const code = stripComments(text)
    expect(code, '来源列不得退回由 itemType 推导文案的旧三元式').not.toContain("itemType(item)==='deleted' ? '已删除项目'")
    expect(code, '来源列须改用 referenceTypeLabel 映射').toContain('{{ referenceTypeLabel(item) }}')
    expect(code, 'itemType 函数仍存在').toMatch(/function itemType\(item: RecycleItem\)/)
    expect(code, 'itemType 仍驱动 typeFilter').toMatch(/typeFilter\.value === 'all' \|\| itemType\(item\) === typeFilter\.value/)
    // 自证：模板改回旧三元式时上面的否定断言必红（断言对象是剥注释后的文本，与注释无关）。
    const regressed = code.replace('{{ referenceTypeLabel(item) }}', "{{ itemType(item)==='deleted' ? '已删除项目' : '待恢复项目' }}")
    expect(regressed, '反证注入点须命中').not.toBe(code)
    expect(regressed, '旧三元式回归必须使断言失守').toContain("itemType(item)==='deleted' ? '已删除项目'")
    expect(text, '统计不再读 i.deleted').not.toMatch(/\bi\.deleted\b/)
    expect(text, 'itemType 不再读 item.deleted').not.toMatch(/\bitem\.deleted\b/)
  })
})
