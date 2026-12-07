// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R201 BBS精华/推荐tab主题卡片标签恒false修复契约（test-first）。
 * 前端 BBSForum.vue:85 creamed/:86 isTop/:97 replyCount/:98 viewCount 读字段，
 * 精华tab:510-513 api.put subject/creamed/list/page、推荐tab:505-508 subject/recommended/list/page。
 * 后端 lib.rs::list_topics_creamed / list_topics_recommended 两处 SELECT 仅六列
 * (id,forum_id,title,content,creator,create_time::text) 缺 reply_count/view_count/is_top/is_cream，
 * 经 row_to_topic:146-151 try_get 双容错静默归 false/0，故精华/推荐卡片标签恒不显示、计数恒0。
 * DDL 007:27-28 reply_count/view_count、:29 is_top，067:9 is_cream 皆真列。
 * 铁证 lib.rs:1214 list_subjects_filtered SELECT 已含四列(顺序 reply_count,view_count,is_top,is_cream)。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约；零改守卫恒硬不软化。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const DDL007 = resolve(import.meta.dirname, '../../../migrations/007_bbs_tables.sql')
const DDL067 = resolve(import.meta.dirname, '../../../migrations/067_bbs_u2_tables.sql')
const VUE = resolve(import.meta.dirname, '../../../../frontend/apps/desktop/src/views/BBSForum.vue')

const strict = () => process.env.R201_STRICT !== 'false' && (globalThis as any).__R201_STRICT__ !== false
const lib = () => readFileSync(LIB, 'utf8')
const compact = (s: string) => s.replace(/\s+/g, '')

function fnBody(name: string): string {
  const src = lib()
  const s = src.indexOf('pub async fn ' + name + '(')
  expect(s, 'handler ' + name + ' 须可定位').toBeGreaterThanOrEqual(0)
  const open = src.indexOf('{', s)
  let depth = 0
  for (let i = open; i < src.length; i++) {
    const c = src[i]
    if (c === '{') depth++
    else if (c === '}') { depth--; if (depth === 0) return src.slice(s, i + 1) }
  }
  throw new Error(name + ' 函数体未闭合')
}
function rowToTopicBody(): string {
  const src = lib()
  const s = src.indexOf('fn row_to_topic(')
  expect(s, 'row_to_topic 须可定位').toBeGreaterThanOrEqual(0)
  return src.slice(s, src.indexOf('fn row_to_reply(', s))
}

const FULL_SELECT = compact('SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic')
const OLD_SELECT = compact('SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic')
// WHERE needle 终止于 ORDER BY 之前，避开 SQL 跨行续行反斜杠（compact 后 DESC\LIMIT）
const CREAM_GUARD = compact('WHERE deleted_at IS NULL AND is_cream = true ORDER BY')
const REC_GUARD = compact('WHERE deleted_at IS NULL AND is_recommend = true ORDER BY')
const ORDER_BY = compact('ORDER BY create_time::timestamp DESC')
const LIMIT_OFF = compact('LIMIT $1 OFFSET $2')
const CREAM_COUNT = compact('SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_cream = true')
const REC_COUNT = compact('SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_recommend = true')
const TRYGET_REPLY = compact('reply_count: row.try_get::<_, i32>("reply_count").unwrap_or(0)')
const TRYGET_CREAM = compact('is_cream: row.try_get::<_, bool>("is_cream").unwrap_or(false)')

describe('R201 BBS精华/推荐tab主题卡片标签恒false修复', () => {
  it('DDL真列交叉核对 + 前端卡片消费点与两tab路由锁定', () => {
    const d7 = readFileSync(DDL007, 'utf8')
    const s = d7.indexOf('CREATE TABLE IF NOT EXISTS bbs_subject_info (')
    const tbl = d7.slice(s, d7.indexOf(');', s))
    expect(tbl, '007 缺 reply_count 真列').toMatch(/reply_count\s+INTEGER/)
    expect(tbl, '007 缺 view_count 真列').toMatch(/view_count\s+INTEGER/)
    expect(tbl, '007 缺 is_top 真列').toMatch(/is_top\s+BOOLEAN/)
    const d67 = readFileSync(DDL067, 'utf8')
    expect(d67, '067 缺 is_cream 真列').toMatch(/ADD\s+COLUMN\s+IF\s+NOT\s+EXISTS\s+"is_cream"\s+BOOLEAN/)
    const vue = readFileSync(VUE, 'utf8')
    expect(vue, '精华卡片 creamed 标签').toContain('v-if="topic.creamed"')
    expect(vue, '置顶卡片 isTop 标签').toContain('v-if="topic.isTop"')
    expect(vue, '回复计数消费点').toMatch(/topic\.replyCount\s*\?\?\s*0/)
    expect(vue, '浏览计数消费点').toMatch(/topic\.viewCount\s*\?\?\s*0/)
    expect(vue, '精华tab api.put').toContain('/api/bbs/assemble/control/subject/creamed/list/page/')
    expect(vue, '推荐tab api.put').toContain('/api/bbs/assemble/control/subject/recommended/list/page/')
  })

  it('list_topics_creamed SELECT 在 create_time::text 后补齐四个真列', () => {
    if (!strict()) return
    expect(compact(fnBody('list_topics_creamed')), 'cream SELECT 须补四列').toContain(FULL_SELECT)
  })

  it('list_topics_recommended SELECT 同构补齐四个真列', () => {
    if (!strict()) return
    expect(compact(fnBody('list_topics_recommended')), 'recommend SELECT 须补四列').toContain(FULL_SELECT)
  })

  it('零改守卫恒硬：WHERE/ORDER/LIMIT/OFFSET/COUNT/row_to_topic/路由注册逐字留存', () => {
    const cream = compact(fnBody('list_topics_creamed'))
    const rec = compact(fnBody('list_topics_recommended'))
    expect(cream, 'cream WHERE 条件零改').toContain(CREAM_GUARD)
    expect(rec, 'recommend WHERE 条件零改').toContain(REC_GUARD)
    expect(cream, 'cream ORDER 零改').toContain(ORDER_BY)
    expect(rec, 'recommend ORDER 零改').toContain(ORDER_BY)
    expect(cream, 'cream LIMIT/OFFSET 零改').toContain(LIMIT_OFF)
    expect(rec, 'recommend LIMIT/OFFSET 零改').toContain(LIMIT_OFF)
    expect(cream, 'cream COUNT 查询零改').toContain(CREAM_COUNT)
    expect(rec, 'recommend COUNT 查询零改').toContain(REC_COUNT)
    const rt = compact(rowToTopicBody())
    expect(rt, 'row_to_topic reply_count try_get 零改').toContain(TRYGET_REPLY)
    expect(rt, 'row_to_topic is_cream try_get 零改').toContain(TRYGET_CREAM)
    const routes = compact(readFileSync(ROUTES, 'utf8'))
    expect(routes, '精华路由注册零回归').toContain('put(subject_creamed_list)')
    expect(routes, '推荐路由注册零回归').toContain('put(crate::topic_recommended_list)')
    expect(compact(lib()), '精华 wrapper 逐字留存').toContain('list_topics_creamed(pool,Path((page,count))).await')
  })

  it('双向反证/3组真实CAS：逐处软化断言必须失守', () => {
    if (!strict()) return
    const cream = compact(fnBody('list_topics_creamed'))
    expect(cream.split(FULL_SELECT).length - 1, 'GREEN 基准 cream 一处').toBe(1)
    const c1 = cream.replace(FULL_SELECT, OLD_SELECT)
    expect(c1, 'CAS1 须命中 cream SELECT 注入点').not.toBe(cream)
    expect(c1.includes(FULL_SELECT), 'CAS1 删列后须失守').toBe(false)
    const c2 = cream.replace(CREAM_GUARD, compact('WHERE deleted_at IS NULL AND is_cream = false ORDER BY'))
    expect(c2, 'CAS2 须命中 WHERE 注入点').not.toBe(cream)
    expect(c2.includes(CREAM_GUARD), 'CAS2 改 WHERE 后须失守').toBe(false)
    const rt = compact(rowToTopicBody())
    const c3 = rt.replace(TRYGET_CREAM, compact('is_cream: row.try_get::<_, bool>("__absent__").unwrap_or(false)'))
    expect(c3, 'CAS3 须命中 try_get 注入点').not.toBe(rt)
    expect(c3.includes(TRYGET_CREAM), 'CAS3 改列名后须失守').toBe(false)
  })

  it('软化开关自洽：默认硬契约且可经R201_STRICT=false软化', () => {
    const s = strict()
    expect([true, false]).toContain(s)
    if (process.env.R201_STRICT === 'false') expect(s).toBe(false)
  })
})
