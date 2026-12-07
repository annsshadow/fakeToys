// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R186 application/list 创建时间字段透出契约（test-first）。
 * program_center/src/lib.rs 的 applications handler SELECT 漏 create_time、
 * Map::from_iter 无 createTime 键，致 AdminProgramsView / SystemOperationsView
 * 用户可见『创建时间 {{ String(app.createTime ?? '—') }}』列恒破折号。
 * 本契约行为级读源码精确定位 applications 函数体，断言 SELECT 含 create_time
 * 且序列化含 createTime 键取 create_time(NULL 兜底)。strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R186_STRICT !== 'false' && (globalThis as any).__R186_STRICT__ !== false

const DIR = import.meta.dirname
const LIB = resolve(DIR, '../../../../../backend/crates/program_center/src/lib.rs')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')

/** 精确定位 applications handler 函数体（到下一个顶层 fn 声明） */
const applicationsBody = (src: string) => {
  const start = src.indexOf('pub async fn applications(')
  if (start < 0) return ''
  const rest = src.slice(start)
  const nxt = rest.search(/\n(?:pub\s+)?(?:async\s+)?fn\s/)
  return nxt < 0 ? rest : rest.slice(0, nxt)
}

/** SELECT 片段是否从 x_applications 取出 create_time 列 */
const selectHasCreateTime = (body: string) => {
  const m = body.match(/"(SELECT[^"]*FROM\s+x_applications[^"]*)"/i)
  return !!m && /\bcreate_time\b/.test(m![1])
}

/** 序列化是否含 createTime 键取自 create_time 且 NULL 兜底 */
const serHasCreateTime = (body: string) =>
  compact(body).includes(
    '"createTime".to_string(),Value::String(row.get::<_,Option<String>>("create_time").unwrap_or_default())',
  )

describe('R186 application/list 补 create_time：SELECT + 序列化 createTime', () => {
  it('① applications 的 SELECT 已含 create_time 列', () => {
    if (!strict()) return
    const src = read(LIB)
    expect(src.length, 'lib.rs 须可读').toBeGreaterThan(0)
    const body = applicationsBody(src)
    expect(body.length, '须定位到 applications 函数体').toBeGreaterThan(0)
    expect(body, '须定位 applications handler 而非 current_style').toContain('pub async fn applications(')
    expect(selectHasCreateTime(body), 'SELECT ... FROM x_applications 须含 create_time').toBe(true)
  })

  it('② 序列化 Map::from_iter 已增 createTime 键取自 create_time', () => {
    if (!strict()) return
    expect(serHasCreateTime(applicationsBody(read(LIB))), 'createTime 键须取 create_time 并 unwrap_or_default').toBe(true)
  })

  it('③ 双向反证 3 组 CAS：旧/错位状态必被检测器判失败', () => {
    if (!strict()) return
    const goodSel = 'pub async fn applications() { "SELECT id, name, app_id, disable, create_time FROM x_applications ORDER BY name" }'
    const oldSel = 'pub async fn applications() { "SELECT id, name, app_id, disable FROM x_applications ORDER BY name" }'
    expect(selectHasCreateTime(goodSel)).toBe(true)
    expect(selectHasCreateTime(oldSel), 'CAS1: 旧 SELECT(无 create_time)须判失败').toBe(false)
    const goodSer = '"createTime".to_string(), Value::String(row.get::<_, Option<String>>("create_time").unwrap_or_default()),'
    const wrongCol = '"createTime".to_string(), Value::String(row.get::<_, Option<String>>("app_name").unwrap_or_default()),'
    const noFallback = '"createTime".to_string(), Value::String(row.get::<_, Option<String>>("create_time")),'
    expect(serHasCreateTime(goodSer)).toBe(true)
    expect(serHasCreateTime(wrongCol), 'CAS2: 错列 app_name 须判失败').toBe(false)
    expect(serHasCreateTime(noFallback), 'CAS3: 缺 NULL 兜底须判失败').toBe(false)
  })

  it('④ 软化开关自洽：R186_STRICT=false 时全部断言跳过', () => {
    if (!strict()) {
      expect(strict()).toBe(false)
      return
    }
    expect(strict()).toBe(true)
  })
})
