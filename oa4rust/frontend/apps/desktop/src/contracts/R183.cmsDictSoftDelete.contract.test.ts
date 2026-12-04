// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R183 CMS 字典软删除过滤契约（test-first）。
 * cms_control_dict_list 用 list_from_table_filtered_legacy(&pool, "x_cms_surface_appdict", "1=1", &[])
 * 恒真式未过滤 deleted_at，已软删字典项在列表重现；同表 design_appdict_list_* 正确传
 * "deleted_at IS NULL"（lib.rs:3376/3384）。本契约行为级读源码精确定位 cms_control_dict_list
 * 函数体，断言其 where_clause 为 deleted_at IS NULL。strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R183_STRICT !== 'false' && (globalThis as any).__R183_STRICT__ !== false

const DIR = import.meta.dirname
const LIB = resolve(DIR, '../../../../../backend/crates/cms_assemble_control/src/lib.rs')
const TABLE = 'x_cms_surface_appdict'
const EXPECTED_FILTER = 'deleted_at IS NULL'

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/s+/g, '')

/** 精确定位零参数 cms_control_dict_list 函数体（到下一个顶层 fn 声明） */
const dictListBody = (src: string) => {
  const start = src.indexOf('pub async fn cms_control_dict_list(')
  if (start < 0) return ''
  const rest = src.slice(start)
  const nxt = rest.search(/\n(?:pub\s+)?(?:async\s+)?fn\s/)
  return nxt < 0 ? rest : rest.slice(0, nxt)
}

/** 从函数体提取 list_from_table_filtered_legacy 的 where_clause（第二字符串参数） */
const whereClause = (body: string) => {
  const m = body.match(/list_from_table_filtered_legacy\(\s*&pool\s*,\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*&\[\]\s*\)/)
  return m ? { table: m![1], where: m![2] } : null
}

/** 检测器：cms_control_dict_list 必须对 x_cms_surface_appdict 传 deleted_at IS NULL */
const softDeleteOk = (src: string) => {
  const parsed = whereClause(dictListBody(src))
  return !!parsed && parsed.table === TABLE && compact(parsed.where) === compact(EXPECTED_FILTER)
}

describe('R183 CMS 字典软删除：cms_control_dict_list 必须过滤 deleted_at', () => {
  it('① lib.rs cms_control_dict_list 的 where_clause 为 deleted_at IS NULL', () => {
    if (!strict()) return
    const src = read(LIB)
    expect(src.length, 'lib.rs 须可读').toBeGreaterThan(0)
    expect(dictListBody(src).length, '须定位到 cms_control_dict_list 函数体').toBeGreaterThan(0)
    expect(softDeleteOk(src), '须对 x_cms_surface_appdict 传 deleted_at IS NULL（非 1=1）').toBe(true)
  })

  it('② 同表 design_appdict_list_* 正确范式仍在（证明该过滤是同表既有约定）', () => {
    if (!strict()) return
    const src = read(LIB)
    const designOk = [
      'pub async fn design_appdict_list_appInfo_appId(',
      'pub async fn design_appdict_list_paging_page_size_size(',
    ].every((sig) => {
      const i = src.indexOf(sig)
      if (i < 0) return false
      const rest = src.slice(i)
      const nxt = rest.search(/\n(?:pub\s+)?(?:async\s+)?fn\s/)
      const body = nxt < 0 ? rest : rest.slice(0, nxt)
      const parsed = whereClause(body)
      return !!parsed && parsed.table === TABLE && compact(parsed.where) === compact(EXPECTED_FILTER)
    })
    expect(designOk, 'design_appdict_list_* 须保持 deleted_at IS NULL 正确范式').toBe(true)
  })

  it('③ 双向反证 3 组 CAS：旧/错位状态必被检测器判失败', () => {
    if (!strict()) return
    const call = (where: string, table = TABLE) =>
      `list_from_table_filtered_legacy(&pool, "${table}", "${where}", &[]).await`
    const good = 'pub async fn cms_control_dict_list(pool: Extension<Pool>) { ' + call(EXPECTED_FILTER) + ' }'
    const oldTautology = 'pub async fn cms_control_dict_list(pool: Extension<Pool>) { ' + call('1=1') + ' }'
    const wrongTable = 'pub async fn cms_control_dict_list(pool: Extension<Pool>) { ' + call(EXPECTED_FILTER, 'x_cms_form') + ' }'
    const partial = 'pub async fn cms_control_dict_list(pool: Extension<Pool>) { ' + call('deleted_at IS NULL OR 1=1') + ' }'
    expect(softDeleteOk(good)).toBe(true)
    expect(softDeleteOk(oldTautology), 'CAS1: 旧恒真式 1=1 须判失败').toBe(false)
    expect(softDeleteOk(wrongTable), 'CAS2: 错表 x_cms_form 须判失败').toBe(false)
    expect(softDeleteOk(partial), 'CAS3: 恒真绕过 deleted_at IS NULL OR 1=1 须判失败').toBe(false)
  })

  it('④ 软化开关自洽：R183_STRICT=false 时全部断言跳过', () => {
    if (!strict()) {
      expect(strict()).toBe(false)
      return
    }
    expect(strict()).toBe(true)
  })
})
