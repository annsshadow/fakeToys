// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R234 A 类：cms fileinfo_u2_filter 把请求体 originalName 直接绑定进
// ILIKE '%' || $2 || '%' 模式。用户输入里的 % / _ 不被转义时，模糊检索
// 退化为通配注入：搜 "%" 命中全表、搜 "_" 命中任意单字符，既是语义错误
// 也是全表扫描风险。共享层已有 shared::db::escape_like（对齐 既有
// StringTools.escapeSqlLikeKey），cms 同 crate 其它模糊检索也已先转义。
// 本测试编码 why：originalName 必须在进入 COUNT/list 两条 ILIKE 之前先
// escape_like 并 shadow 回同名变量；SQL 模式串逐字保留（不加 ESCAPE）；
// canonical 定义、R233 attendance 两处 shadow、真值不得入库。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
// C7 拆分后 db 模块在 shared_db（shared 只剩 facade）。
const SHARED_DB = resolve(import.meta.dirname, '../../shared_db/src/db/mod.rs')
const ATT_LIB = resolve(import.meta.dirname, '../../attendance_assemble_control/src/lib.rs')
const SELF = resolve(import.meta.dirname, 'R234.cmsLikeWildcardInjection.contract.test.ts')
const read = (p: string): string => readFileSync(p, 'utf8')
const lib = read(LIB)

// pub async fn <name>( 起切片到下一个 pub async fn 或文件尾。
function fnBody(src: string, name: string): string {
  const start = src.indexOf('pub async fn ' + name + '(')
  if (start < 0) return ''
  const next = src.indexOf('pub async fn ', start + 1)
  return src.slice(start, next < 0 ? src.length : next)
}

const SHADOW = /let\s+original_name\s*=\s*shared::db::escape_like\s*\(\s*&original_name\s*\)\s*;/

describe('R234 cms fileinfo 模糊检索 LIKE 通配符转义', () => {
  it('A: fileinfo_u2_filter 的 originalName 须经 escape_like shadow', () => {
    const body = fnBody(lib, 'fileinfo_u2_filter')
    // 缺陷形态：u2_body_str 后直接绑定进 ILIKE，无 shadow（当前→RED）。
    expect(
      SHADOW.test(body),
      'originalName 必须经 shared::db::escape_like shadow 后才绑定进 ILIKE 模式（当前未转义→RED）',
    ).toBe(true)
  })

  it('B: escape_like shadow 须在原始取值之后、首条 ILIKE 模式之前', () => {
    const body = fnBody(lib, 'fileinfo_u2_filter')
    const extract = body.indexOf('u2_body_str(&body, "originalName")')
    const m = SHADOW.exec(body)
    const esc = m ? m.index : -1
    const firstLike = body.indexOf('ILIKE')
    expect(
      esc > extract && esc < firstLike,
      '转义必须发生在取值之后、COUNT 查询 ILIKE 之前（当前无 shadow→RED）',
    ).toBe(true)
  })

  it('C: escape_like shadow 须在第二条（list）ILIKE 之前，覆盖两条查询', () => {
    const body = fnBody(lib, 'fileinfo_u2_filter')
    const extract = body.indexOf('u2_body_str(&body, "originalName")')
    const m = SHADOW.exec(body)
    const esc = m ? m.index : -1
    const firstLike = body.indexOf('ILIKE')
    const secondLike = firstLike < 0 ? -1 : body.indexOf('ILIKE', firstLike + 1)
    expect(
      esc > extract && esc < secondLike && secondLike > firstLike,
      '转义须早于 list 查询的第二条 ILIKE，确保两条 SQL 均用转义值（当前无 shadow→RED）',
    ).toBe(true)
  })

  it('CAS1: 两处 ILIKE 模式串逐字保留且不加 ESCAPE 子句', () => {
    const pat = "AND ($2 = '' OR original_name ILIKE '%' || $2 || '%')"
    const n = lib.split(pat).length - 1
    expect(n >= 2, 'COUNT/list 两条 ILIKE 模式串须逐字保留两处（当前 ' + n + ' 处）').toBe(true)
    expect(
      lib.includes("ILIKE '%' || $2 || '%' ESCAPE"),
      '不得给模式串追加 ESCAPE 子句改变现有 SQL 形状',
    ).toBe(false)
  })

  it('CAS2: canonical escape_like 定义与三段替换未退化', () => {
    const db = read(SHARED_DB)
    expect(db.includes('pub fn escape_like(input: &str) -> String'),
      'canonical escape_like 定义须保留').toBe(true)
    for (const frag of ['\\\\', '\\%', '\\_']) {
      expect(db.includes(frag), 'escape_like 三段替换须保留: ' + frag).toBe(true)
    }
  })

  it('CAS3: R233 attendance 两处 filter_name shadow 不回退', () => {
    const att = read(ATT_LIB)
    const shadow = 'let filter_name = shared::db::escape_like(&filter_name);'
    const n = att.split(shadow).length - 1
    expect(n >= 2, 'attendance group/shift 两处 escape_like shadow 须保留（当前 ' + n + ' 处）').toBe(true)
  })

  it('CAS4: 测试与实现无真值泄露', () => {
    const self = read(SELF)
    const secretish = /(postgres|mysql|mongodb):\/\/[^\s']+:[^\s']+@|Bearer\s+[A-Za-z0-9._-]{20,}|(password|secret|token)\s*[=:]\s*['"]?[A-Za-z0-9]{12,}/
    expect(secretish.test(self), '测试文件不得含真值连接串/口令/token').toBe(false)
    expect(secretish.test(lib), '实现文件不得含真值连接串/口令/token').toBe(false)
  })
})
