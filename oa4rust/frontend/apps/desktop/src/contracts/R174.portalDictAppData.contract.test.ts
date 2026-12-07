// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R174 门户字典数据列恒破折号修复契约（test-first）。
 * 后端 dict_list 的 SELECT 漏 app_data、序列化无 appData 键，
 * 致 PortalDictDesignerApp.vue:24 的 item.appData 恒空 → 渲染破折号。
 * 本契约行为级读源码断言：SELECT 增 app_data、序列化增 appData 键取 app_data(NULL 兜底空串)。
 * strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R174_STRICT !== 'false' && (globalThis as any).__R174_STRICT__ !== false

const DIR = import.meta.dirname
const LIB = resolve(DIR, '../../../../../backend/crates/portal_assemble_designer/src/lib.rs')
const VIEW = resolve(DIR, '../views/PortalDictDesignerApp.vue')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

/** 截取 dict_list 函数体（到下一个顶层 fn 声明） */
const dictListBody = (src: string) => {
  // 精确定位零参数 dict_list（:3737），排除 dict_list_paging_page_size_size / dict_list_portal_portalId 前缀误匹配
  const start = src.indexOf('pub async fn dict_list(pool: Extension<Pool>)')
  if (start < 0) return ''
  const rest = src.slice(start)
  const nxt = rest.search(/\n(?:pub\s+)?(?:async\s+)?fn\s/)
  return nxt < 0 ? rest : rest.slice(0, nxt)
}

/** 检测 SELECT 片段是否含 app_data 列且指向 x_portal_dict */
const selectHasAppData = (sql: string) =>
  /\bFROM\s+x_portal_dict\b/i.test(sql) && /\bapp_data\b/.test(sql)

/** 检测序列化片段是否用 app_data 填 appData 键并 NULL 兜底 */
const serHasAppData = (frag: string) =>
  compact(frag).includes(
    '"appData".to_string(),Value::String(row.get::<_,Option<String>>("app_data").unwrap_or_default())',
  )

const selectOk = (src: string) => {
  const m = dictListBody(src).match(/SELECT[\s\S]*?FROM\s+x_portal_dict/i)
  return !!m && selectHasAppData(m![0])
}
const appDataOk = (src: string) => serHasAppData(dictListBody(src))

describe('R174 门户字典数据列修复：SELECT 增 app_data + 序列化增 appData 键', () => {
  it('① dict_list 的 SELECT 已含 app_data 列', () => {
    if (!strict()) return
    const src = read(LIB)
    expect(src.length, 'lib.rs 须可读').toBeGreaterThan(0)
    expect(dictListBody(src).length, '须定位到 dict_list 函数体').toBeGreaterThan(0)
    expect(dictListBody(src), '须定位零参数 dict_list 而非 paging/portal 版本').toContain('pub async fn dict_list(pool: Extension<Pool>)')
    expect(selectOk(src), 'SELECT ... FROM x_portal_dict 须含 app_data 列').toBe(true)
  })

  it('② 序列化已增 appData 键，取自 app_data 且 NULL 兜底空串', () => {
    if (!strict()) return
    expect(appDataOk(read(LIB)), 'appData 键须取 app_data 并 unwrap_or_default').toBe(true)
  })

  it('③ 前端视图真实消费 item.appData（证明后端必须提供该字段）', () => {
    if (!strict()) return
    const vue = read(VIEW)
    expect(vue.length, 'PortalDictDesignerApp.vue 须可读').toBeGreaterThan(0)
    expect(vue.includes('item.appData'), '数据列须渲染 item.appData').toBe(true)
  })

  it('④ 双向反证 3 组 CAS：旧/错位状态必被检测器判失败', () => {
    if (!strict()) return
    const GOOD_SQL = 'SELECT id, name, app_name, app_data, create_time FROM x_portal_dict WHERE deleted_at IS NULL'
    const OLD_SQL = 'SELECT id, name, app_name, create_time FROM x_portal_dict WHERE deleted_at IS NULL'
    expect(selectHasAppData(GOOD_SQL)).toBe(true)
    expect(selectHasAppData(OLD_SQL), 'CAS1: 旧 SELECT(无 app_data)须判失败').toBe(false)
    const GOOD_SER = '"appData".to_string(), Value::String(row.get::<_, Option<String>>("app_data").unwrap_or_default()),'
    const WRONG_COL = '"appData".to_string(), Value::String(row.get::<_, Option<String>>("app_name").unwrap_or_default()),'
    const NO_FALLBACK = '"appData".to_string(), Value::String(row.get::<_, Option<String>>("app_data")),'
    expect(serHasAppData(GOOD_SER)).toBe(true)
    expect(serHasAppData(WRONG_COL), 'CAS2: 错列 app_name 须判失败').toBe(false)
    expect(serHasAppData(NO_FALLBACK), 'CAS3: 缺 NULL 兜底须判失败').toBe(false)
  })

  it('⑤ 软化开关自洽：R174_STRICT=false 时全部断言跳过', () => {
    if (!strict()) {
      expect(strict()).toBe(false)
      return
    }
    expect(strict()).toBe(true)
  })
})
