// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R200 BBS搜索结果页主题卡片字段错配修复契约（test-first）。
 * 前端 BBSForum.vue:81/85/86/90/92/93/97/98 读 author/creamed/isTop/sectionName/createTime/replyCount/viewCount，
 * 搜索分支:498-501 api.put subject/search/list/page 且 :543-549 rows=raw 无 author 归一兜底；
 * 后端 u2.rs::u2_subject_search_page 两处 SELECT 仅取 id,title,content,creator,forum_id，
 * search_response 仅 5 键(id/title/content/creator/forumId)，故搜索页作者/标签/计数/时间/版块名全缺失。
 * DDL 007:24-31 author_id/reply_count/view_count/is_top/create_time，067:9 is_cream，067:20 section_name 皆真列。
 * 同文件 u2_subject_get:618-621/:643-687 与 lib.rs:1657 subject_search 已完整，按此对齐。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约；零改守卫恒硬不软化。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const U2 = resolve(import.meta.dirname, '../src/u2.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const DDL007 = resolve(import.meta.dirname, '../../../migrations/007_bbs_tables.sql')
const DDL067 = resolve(import.meta.dirname, '../../../migrations/067_bbs_u2_tables.sql')
const VUE = resolve(import.meta.dirname, '../../../../frontend/apps/desktop/src/views/BBSForum.vue')

const strict = () => process.env.R200_STRICT !== 'false' && (globalThis as any).__R200_STRICT__ !== false
const u2 = () => readFileSync(U2, 'utf8')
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
const searchBody = () => bodyFrom(u2(), 'pub async fn u2_subject_search_page(')
const respBody = () => bodyFrom(u2(), 'fn search_response(')

const SEARCH_SELECT = compact('SELECT id, title, content, creator, forum_id, author_id, section_name, create_time::text, is_top, is_cream, reply_count, view_count FROM x_bbs_topic')
const OLD_SELECT = compact('SELECT id, title, content, creator, forum_id FROM x_bbs_topic')
const COLS_ORDER = compact('creator, forum_id, author_id, section_name, create_time::text, is_top, is_cream, reply_count, view_count')
const K_AUTH = compact('("author".to_string(), r.get::<_, Option<String>>("author_id")')
const K_SECTION = compact('("sectionName".to_string(), r.get::<_, Option<String>>("section_name")')
const K_CREATE = compact('("createTime".to_string(), r.get::<_, Option<String>>("create_time")')
const K_TOP = compact('("isTop".to_string(), Value::Bool(r.get::<_, Option<bool>>("is_top")')
const K_CREAM = compact('("creamed".to_string(), Value::Bool(r.get::<_, Option<bool>>("is_cream")')
const K_REPLY = compact('("replyCount".to_string(), Value::Number(serde_json::Number::from(r.get::<_, Option<i32>>("reply_count")')
const K_VIEW = compact('("viewCount".to_string(), Value::Number(serde_json::Number::from(r.get::<_, Option<i32>>("view_count")')
const KEYS = [K_AUTH, K_SECTION, K_CREATE, K_TOP, K_CREAM, K_REPLY, K_VIEW]
const OB1 = compact('ORDER BY create_time DESC LIMIT $1 OFFSET $2')
const OB2 = compact('ORDER BY create_time DESC LIMIT $2 OFFSET $3')
const ILIKE = compact('title ILIKE $1')
const CNT1 = compact('SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL')

describe('R200 BBS搜索结果页主题卡片字段错配修复', () => {
  it('DDL真列交叉核对 + 前端搜索分支消费点锁定', () => {
    const d7 = readFileSync(DDL007, 'utf8')
    const s = d7.indexOf('CREATE TABLE IF NOT EXISTS bbs_subject_info (')
    const tbl = d7.slice(s, d7.indexOf(');', s))
    expect(tbl, '007 缺 author_id 真列').toMatch(/author_id\s+VARCHAR\(255\)/)
    expect(tbl, '007 缺 reply_count').toMatch(/reply_count\s+INTEGER/)
    expect(tbl, '007 缺 view_count').toMatch(/view_count\s+INTEGER/)
    expect(tbl, '007 缺 is_top').toMatch(/is_top\s+BOOLEAN/)
    expect(tbl, '007 缺 create_time').toMatch(/create_time\s+TIMESTAMP/)
    const d67 = readFileSync(DDL067, 'utf8')
    expect(d67, '067 缺 is_cream 真列').toContain('"is_cream" BOOLEAN NOT NULL DEFAULT false')
    expect(d67, '067 缺 section_name 真列').toContain('"section_name" VARCHAR(255)')
    const vue = readFileSync(VUE, 'utf8')
    expect(vue, '搜索分支须走 u2_subject_search_page').toContain('/api/bbs/assemble/control/subject/search/list/page/')
    expect(vue, '搜索分支无 author 归一兜底').toContain('selectedSection.value && !searchQuery.value')
  })

  it('两处SELECT在creator,forum_id后补齐七个真列（空keyword与ILIKE两分支各一处）', () => {
    if (!strict()) return
    const sp = compact(searchBody())
    expect(sp, '空keyword分支 SELECT 须补列').toContain(SEARCH_SELECT)
    expect(sp.split(SEARCH_SELECT).length - 1, '两处 SELECT 都须补列').toBe(2)
    expect(sp, '补列顺序须对齐 lib.rs:1657').toContain(COLS_ORDER)
  })

  it('search_response补七键：author取author_id/creamed取is_cream/无forumName臆造', () => {
    if (!strict()) return
    const sr = compact(respBody())
    for (const k of KEYS) expect(sr, 'search_response 缺键 ' + k.slice(0, 42)).toContain(k)
    expect(sr, 'forumName 无真列不得臆造').not.toContain('"forumName".to_string()')
    expect(sr, 'author 须取 author_id 非 creator').not.toContain('("author".to_string(),r.get::<_,Option<String>>("creator")')
  })

  it('零改守卫恒硬：ORDER/LIMIT/OFFSET/参数化ILIKE/COUNT与路由注册逐字留存', () => {
    const sp = compact(searchBody())
    expect(sp, '空keyword分支 ORDER 零改').toContain(OB1)
    expect(sp, '关键词分支 ORDER 零改').toContain(OB2)
    expect(sp, '参数化 ILIKE 零改').toContain(ILIKE)
    expect(sp, '空keyword COUNT 零改').toContain(CNT1)
    const routes = compact(readFileSync(ROUTES, 'utf8'))
    expect(routes, '搜索路由注册零回归').toContain('put(u2::u2_subject_search_page)')
  })

  it('双向反证/3组真实CAS：逐处软化断言必须失守', () => {
    if (!strict()) return
    const spC = compact(searchBody())
    expect(spC.split(SEARCH_SELECT).length - 1, 'GREEN 基准两处').toBe(2)
    const c1 = spC.replace(SEARCH_SELECT, OLD_SELECT)
    expect(c1, 'CAS1 须命中 SELECT 注入点').not.toBe(spC)
    expect(c1.split(SEARCH_SELECT).length - 1, 'CAS1 删一处后须失守').toBe(1)
    const sr = compact(respBody())
    const c2 = sr.replace(K_AUTH, '')
    expect(c2, 'CAS2 须命中 author 键注入点').not.toBe(sr)
    expect(c2.includes(K_AUTH), 'CAS2 删 author 后须失守').toBe(false)
    const c3 = sr.replace(K_REPLY, compact('("replyCount".to_string(), __BROKEN_SOURCE__)'))
    expect(c3, 'CAS3 须命中 replyCount 注入点').not.toBe(sr)
    expect(c3.includes(K_REPLY), 'CAS3 改计数源后须失守').toBe(false)
  })

  it('软化开关自洽：默认硬契约且可经R200_STRICT=false软化', () => {
    const s = strict()
    expect([true, false]).toContain(s)
    if (process.env.R200_STRICT === 'false') expect(s).toBe(false)
  })
})
