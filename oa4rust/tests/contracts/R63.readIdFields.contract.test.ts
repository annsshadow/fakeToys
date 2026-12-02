// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R63 T-03：read_id 单条 GET 17 列字段吞噬修复的后端行为级活契约。
// 与 Rust 守卫 src/tests.rs::r63_read_id_serialization_tests 双层设防；
// 本文件逐字段按名对齐真 SELECT 列（禁整体 sha256 静态放过），并钉住
// 前端 viewRead 零改消费链与后端输出键的闭环。

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

// 双向反证开关：默认 true 保持硬断言；反证步骤临时改 false 证明断言确为拦点。
const STRICT = true

const libPath = resolve(import.meta.dirname, '../../backend/crates/processplatform_assemble_surface/src/lib.rs')
const vuePath = resolve(import.meta.dirname, '../../frontend/apps/desktop/src/views/ProcessWork.vue')
const routesPath = resolve(import.meta.dirname, '../../backend/crates/processplatform_assemble_surface/src/routes.rs')
const libSrc = readFileSync(libPath, 'utf8')
const vueSrc = readFileSync(vuePath, 'utf8')
const routesSrc = readFileSync(routesPath, 'utf8')

function between(src: string, start: string, end: string): string {
  const s = src.indexOf(start)
  if (s < 0) throw new Error(`missing ${start}`)
  const e = src.indexOf(end, s)
  if (e < 0) throw new Error(`missing ${end} after ${start}`)
  return src.slice(s, e)
}
function compact(s: string): string { return s.replace(/\s+/g, '') }

const HELPER_START = 'fn u2_read_id_row('
const HELPER_END = '#[allow(non_snake_case)]\npub async fn read_id('
const READID_START = 'pub async fn read_id('
const READID_END = '#[allow(non_snake_case)]\npub async fn read_id_manage('
const helper = between(libSrc, HELPER_START, HELPER_END)
const readId = between(libSrc, READID_START, READID_END)
const helperC = compact(helper)

// 与真实 SELECT 一一对应；无 status/source 真列。
const FIELDS: Array<[string, string]> = [
  ['id', 'xid'], ['job', 'xjob'], ['work', 'xwork'], ['workCompleted', 'xworkCompleted'],
  ['read', 'xread'], ['title', 'xtitle'], ['application', 'xapplication'],
  ['applicationName', 'xapplicationName'], ['applicationAlias', 'xapplicationAlias'],
  ['process', 'xprocess'], ['processName', 'xprocessName'], ['serial', 'xserial'],
  ['person', 'xperson'], ['identity', 'xidentity'], ['unit', 'xunit'],
  ['createTime', 'xcreateTime'], ['updateTime', 'xupdateTime'],
]

function pair(field: string, column: string): string {
  return `("${field}".to_string(),Value::String(row.get::<_,Option<String>>("${column}").unwrap_or_default()))`
}

describe('R63 read_id 单条 GET 17 列真字段按名映射（行为级活断言）', () => {
  it('逐字段按名对齐 17 真列，并拒绝伪字段与非安全取值', () => {
    if (STRICT) {
      for (const [field, column] of FIELDS) {
        expect(helperC).toContain(pair(field, column))
      }
    }
    expect(helper).not.toContain('"status".to_string()')
    expect(helper).not.toContain('"source".to_string()')
    expect(helper).toContain('row.get::<_, Option<String>>')

    if (STRICT) {
      // 决定性自证：删掉任一真列映射后，逐字段断言必须失败（非同义反复）。
      const mutated = helperC.replace(pair('title', 'xtitle'), '')
      expect(mutated).not.toBe(helperC)
      const mutatedC = compact(mutated)
      expect(() => {
        for (const [field, column] of FIELDS) {
          if (!mutatedC.includes(pair(field, column))) throw new Error(`missing ${field}←${column}`)
        }
      }).toThrow(/missing title←xtitle/)
    }
  })

  it('read_id 消费共享映射、保持成功/未找到形状且纯只读', () => {
    const c = compact(readId)
    expect(c).toContain('letdata=u2_read_id_row(&row);')
    expect(c).not.toContain('Value::Object(serde_json::Map::from_iter([')
    expect(readId).toContain('ActionResult::success(data)')
    expect(readId).toContain('read not found')
    for (const [, column] of FIELDS) expect(readId).toContain(column)
    expect(readId).toContain('.query_opt(')
    expect(readId).not.toContain('INSERT INTO')
    expect(readId).not.toContain('DELETE FROM')
    expect(readId).not.toMatch(/\bUPDATE\s+\w+\s+SET\b/)
  })

  it('前端 viewRead 零改消费链被后端输出键完整覆盖', () => {
    expect(vueSrc).toContain('d.xtitle ?? d.title ?? id')
    expect(vueSrc).toContain('d.xperson ?? d.person ?? \'—\'')
    expect(vueSrc).toContain('api.get(`/api/processplatform/assemble/surface/read/${id}`)')
    if (STRICT) {
      expect(helperC).toContain('("title".to_string()')
      expect(helperC).toContain('("person".to_string()')
    }
    const outputKeys = FIELDS.map(([field]) => field)
    expect(outputKeys).toContain('title')
    expect(outputKeys).toContain('person')
  })

  it('相邻写端点与 R48 列表映射守卫零回归', () => {
    expect(routesSrc).toContain('.route("/api/processplatform/assemble/surface/read/manage/{id}", get(read_id_manage))')
    expect(routesSrc).toContain('.route("/api/processplatform/assemble/surface/read/{id}/processing", post(read_id_processing))')
    expect(libSrc).toContain('fn u2_read_list_row(')
    expect(libSrc).toContain('rows.iter().map(u2_read_list_row).collect()')
  })
})
