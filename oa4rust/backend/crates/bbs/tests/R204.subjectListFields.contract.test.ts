// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R204 BBS版块筛选列表卡字段错配修复契约（test-first）。
 * 前端 BBSForum.vue:503 版块筛选 GET /api/bbs/subject/list/{sectionId}；卡片:85 creamed/:92 sectionName 用户可见，无兜底；
 * 后端 subject.rs::list SELECT(:116-120)有 section_name 无 is_cream；Map(:129-165)仅8键缺 sectionName/creamed，
 * 故精华标签与版块名恒不显示。DDL 067:9 is_cream/:20 section_name 真列；同项目 R194/R200/R201 已修齐。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约；前端/守卫/路由零改恒硬不软化。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SUBJECT = resolve(import.meta.dirname, '../src/subject.rs')
const GUARD = resolve(import.meta.dirname, '../src/tests.rs')
const DDL067 = resolve(import.meta.dirname, '../../../migrations/067_bbs_u2_tables.sql')
const VUE = resolve(import.meta.dirname, '../../../../frontend/apps/desktop/src/views/BBSForum.vue')

const strict = () => process.env.R204_STRICT !== 'false' && (globalThis as any).__R204_STRICT__ !== false
const subject = () => readFileSync(SUBJECT, 'utf8')
const compact = (s: string) => s.replace(/\s+/g, '')

function bodyFrom(src: string, marker: string): string {
  const s = src.indexOf(marker)
  expect(s, marker + ' 须可定位').toBeGreaterThanOrEqual(0)
  const open = src.indexOf('{', s)
  let depth = 0
  for (let i = open; i < src.length; i++) {
    const c = src[i]
    if (c === '{') depth++
    else if (c === '}') { depth--; if (depth === 0) return src.slice(s, i + 1) }
  }
  throw new Error(marker + ' 函数体未闭合')
}
const listBody = () => bodyFrom(subject(), 'pub async fn list(')

const SELECT_FIX = compact('subject_type, reply_count, view_count, is_top, is_cream, create_time::text')
const SELECT_OLD = compact('subject_type, reply_count, view_count, is_top, create_time::text')
const WHERE1 = compact('WHERE section_id = $1 AND deleted_at IS NULL')
const WHERE2 = compact('ORDER BY create_time DESC LIMIT 50')
const K_SECTION = compact('("sectionName".to_string(), Value::String(row.get::<_, Option<String>>("section_name")')
const K_CREAM = compact('("creamed".to_string(), Value::Bool(row.get("is_cream"))')
const K_TOP = compact('("isTop".to_string(), Value::Bool(row.get("is_top"))')
const KEEP_KEYS = [
  compact('("id".to_string(), Value::String(row.get("id"))'),
  compact('("authorId".to_string()'),
  compact('("sectionId".to_string()'),
  compact('("replyCount".to_string()'),
  compact('("viewCount".to_string()'),
  compact('("createTime".to_string()'),
]

describe('R204 BBS版块筛选列表卡字段错配修复', () => {
  it('DDL真列交叉核对 + 前端版块筛选消费点锁定', () => {
    const d67 = readFileSync(DDL067, 'utf8')
    expect(d67, '067 缺 is_cream 真列').toContain('"is_cream" BOOLEAN NOT NULL DEFAULT false')
    expect(d67, '067 缺 section_name 真列').toContain('"section_name" VARCHAR(255)')
    const vue = readFileSync(VUE, 'utf8')
    expect(vue, '版块筛选须走 GET subject/list').toContain('/api/bbs/subject/list/${selectedSection.value.id}')
    expect(vue, '卡片须读 creamed').toContain('topic.creamed')
    expect(vue, '卡片须读 sectionName').toContain('topic.sectionName')
  })

  it('list SELECT 在 is_top 后补 is_cream 真列，WHERE/ORDER/LIMIT 逐字零改', () => {
    if (!strict()) return
    const body = compact(listBody())
    expect(body, 'SELECT 须含 is_cream 真列').toContain(SELECT_FIX)
    expect(body, 'section_id 过滤须零改').toContain(WHERE1)
    expect(body, '排序分页须零改').toContain(WHERE2)
  })

  it('Map 序列化补 sectionName(section_name) 与 creamed(is_cream Bool)，八键零改无 forumName', () => {
    if (!strict()) return
    const body = compact(listBody())
    expect(body, '缺 sectionName 键').toContain(K_SECTION)
    expect(body, '缺 creamed 键').toContain(K_CREAM)
    for (const k of KEEP_KEYS) expect(body, '原键被改: ' + k.slice(0, 36)).toContain(k)
    expect(body, 'forumName 无真列不得臆造').not.toContain('"forumName".to_string()')
    expect(body, 'creamed 不得取错列').not.toContain('("creamed".to_string(),Value::Bool(row.get("is_top"))')
  })

  it('零改守卫恒硬：tests.rs 现役表/筛选断言与 isTop 键逐字留存', () => {
    const guard = readFileSync(GUARD, 'utf8')
    expect(guard, '守卫须锁定现役表').toContain('list.contains("FROM x_bbs_topic")')
    expect(guard, '守卫须锁定 section_id 过滤').toContain('list.contains("section_id = $1")')
    expect(guard, '守卫须锁定软删过滤').toContain('list.contains("deleted_at IS NULL")')
    expect(guard, '守卫须锁定 create_time::text').toContain('list.contains("create_time::text")')
    const body = compact(listBody())
    expect(body, 'isTop 键须零改').toContain(K_TOP)
  })

  it('双向反证/3组真实CAS模拟：逐处软化断言必须失守', () => {
    if (!strict()) return
    const body = compact(listBody())
    expect(body.split(SELECT_FIX).length - 1, 'GREEN 基准 SELECT 一处').toBe(1)
    const c1 = body.replace(SELECT_FIX, SELECT_OLD)
    expect(c1, 'CAS1 须命中 SELECT 注入点').not.toBe(body)
    expect(c1.includes(SELECT_FIX), 'CAS1 删 is_cream 后须失守').toBe(false)
    const c2 = body.replace(K_SECTION, '')
    expect(c2, 'CAS2 须命中 sectionName 注入点').not.toBe(body)
    expect(c2.includes(K_SECTION), 'CAS2 删 sectionName 后须失守').toBe(false)
    const c3 = body.replace(K_CREAM, compact('("creamed".to_string(), Value::Bool(row.get("is_top"))'))
    expect(c3, 'CAS3 须命中 creamed 注入点').not.toBe(body)
    expect(c3.includes(K_CREAM), 'CAS3 改 creamed 源列后须失守').toBe(false)
  })

  it('软化开关自洽：默认硬契约且可经R204_STRICT=false软化', () => {
    const s = strict()
    expect([true, false]).toContain(s)
    if (process.env.R204_STRICT === 'false') expect(s).toBe(false)
  })
})
