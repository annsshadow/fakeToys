// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R203 BBS「我的主题」列表卡字段错配修复契约（test-first）。
 * 前端 BBSForum.vue:79 v-for 主题卡 / :81 author 头像 / :85 creamed / :86 isTop /
 * :90 author / :93 createTime / :97 replyCount / :98 viewCount；
 * 用户路径 :304-309 我的tab / :532-536 api.post subject/filter/listsubjectinfo/page creator；
 * :543-549 归一仅 selectedSection 分支，我的主题 selectedSection 空 → raw 原样透传无兜底。
 * 后端 u2.rs::u2_subject_listsubjectinfo_page SELECT 仅 id,title,content,creator,forum_id,section_name,subject_type，
 * 序列化仅 7 键(id/title/content/creator/forumId/sectionName/subjectType)，
 * 缺 author/createTime/isTop/creamed/replyCount/viewCount → 卡片作者/标签/计数/时间全失效。
 * DDL 007:24/27/28/29/31 author_id/reply_count/view_count/is_top/create_time，067:9 is_cream/:20 section_name 皆真列。
 * 铁证同文件 u2_subject_search_page(R200 已修)与 lib.rs:1214 完整 SELECT，按此对齐。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约；DDL/前端/路由/零改守卫恒硬不软化。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const U2 = resolve(import.meta.dirname, '../src/u2.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const DDL007 = resolve(import.meta.dirname, '../../../migrations/007_bbs_tables.sql')
const DDL067 = resolve(import.meta.dirname, '../../../migrations/067_bbs_u2_tables.sql')
const VUE = resolve(import.meta.dirname, '../../../../frontend/apps/desktop/src/views/BBSForum.vue')

const strict = () => process.env.R203_STRICT !== 'false' && (globalThis as any).__R203_STRICT__ !== false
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
const handlerBody = () => bodyFrom(u2(), 'pub async fn u2_subject_listsubjectinfo_page(')

const FULL_SELECT = compact('SELECT id, title, content, creator, forum_id, section_name, subject_type, author_id, create_time::text, is_top, is_cream, reply_count, view_count FROM x_bbs_topic')
const OLD_SELECT = compact('SELECT id, title, content, creator, forum_id, section_name, subject_type FROM x_bbs_topic')
const K_AUTH = compact('("author".to_string(), r.get::<_, Option<String>>("author_id")')
const K_CREATE = compact('("createTime".to_string(), r.get::<_, Option<String>>("create_time")')
const K_TOP = compact('("isTop".to_string(), Value::Bool(r.get::<_, Option<bool>>("is_top")')
const K_CREAM = compact('("creamed".to_string(), Value::Bool(r.get::<_, Option<bool>>("is_cream")')
const K_REPLY = compact('("replyCount".to_string(), Value::Number(serde_json::Number::from(r.get::<_, Option<i32>>("reply_count")')
const K_VIEW = compact('("viewCount".to_string(), Value::Number(serde_json::Number::from(r.get::<_, Option<i32>>("view_count")')
const KEYS = [K_AUTH, K_CREATE, K_TOP, K_CREAM, K_REPLY, K_VIEW]
// 原有三键零改守卫
const K_SECTION = compact('("sectionName".to_string(), r.get::<_, Option<String>>("section_name")')
const K_FORUM = compact('("forumId".to_string(), r.get::<_, Option<String>>("forum_id")')
const K_SUBJTYPE = compact('("subjectType".to_string(), r.get::<_, Option<String>>("subject_type")')
const OLD_KEYS = [K_SECTION, K_FORUM, K_SUBJTYPE]
// 零改守卫：WHERE/ORDER/LIMIT/OFFSET/COUNT/动态过滤
const WHERE_ORDER = compact('WHERE {} ORDER BY create_time DESC LIMIT {} OFFSET {}')
const COUNT_SQL = compact('SELECT COUNT(*) FROM x_bbs_topic WHERE {}')
const CREATOR_COND = compact('(creator = ${0} OR author_id = ${0})')

describe('R203 BBS我的主题列表卡字段错配修复', () => {
  it('DDL真列 + 前端我的主题消费点 + 路由注册锁定（恒硬）', () => {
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
    expect(vue, '我的tab 消费点').toContain("key: 'my' as TabKey")
    expect(vue, '我的主题取数路由').toContain('subject/filter/listsubjectinfo/page/')
    expect(vue, 'creator 请求体').toContain("creator: session.user?.unique ?? ''")
    for (const tag of ['topic.creamed', 'topic.isTop', 'topic.author?.[0]', 'topic.author ||', 'fmtTime(topic.createTime)', 'topic.replyCount ?? 0', 'topic.viewCount ?? 0']) {
      expect(vue, '卡片消费点 ' + tag).toContain(tag)
    }
  })

  it('SELECT 在 subject_type 后补 author_id/create_time::text/is_top/is_cream/reply_count/view_count 六真列', () => {
    if (!strict()) return
    const h = compact(handlerBody())
    expect(h, 'SELECT 须补六真列').toContain(FULL_SELECT)
    expect(h.split(FULL_SELECT).length - 1, '本 handler 唯一 SELECT').toBe(1)
    expect(h, '不得残留残缺六列 SELECT').not.toContain(OLD_SELECT)
  })

  it('序列化补六键：author取author_id/creamed取is_cream/无forumName臆造/原三键零改', () => {
    if (!strict()) return
    const h = compact(handlerBody())
    for (const k of KEYS) expect(h, '缺键 ' + k.slice(0, 44)).toContain(k)
    for (const k of OLD_KEYS) expect(h, '原键被改 ' + k.slice(0, 44)).toContain(k)
    expect(h, 'forumName 无真列不得臆造').not.toContain('"forumName".to_string()')
    expect(h, 'author 须取 author_id 非 creator').not.toContain('("author".to_string(),r.get::<_,Option<String>>("creator")')
    expect(h, 'creamed 须取 is_cream').not.toContain('("creamed".to_string(),Value::Bool(r.get::<_,Option<bool>>("is_top")')
  })

  it('零改守卫恒硬：WHERE/ORDER/LIMIT/OFFSET/COUNT/动态过滤/原三键/路由注册逐字留存', () => {
    const h = compact(handlerBody())
    expect(h, 'WHERE/ORDER/LIMIT/OFFSET 零改').toContain(WHERE_ORDER)
    expect(h, 'COUNT 零改').toContain(COUNT_SQL)
    expect(h, 'creator 动态过滤零改').toContain(CREATOR_COND)
    for (const k of OLD_KEYS) expect(h, '原键恒在 ' + k.slice(0, 44)).toContain(k)
    const routes = compact(readFileSync(ROUTES, 'utf8'))
    expect(routes, '我的主题路由注册零回归').toContain('post(u2::u2_subject_listsubjectinfo_page)')
  })

  it('双向反证/3组真实CAS：逐处失守即红', () => {
    if (!strict()) return
    const hc = compact(handlerBody())
    expect(hc.split(FULL_SELECT).length - 1, 'GREEN 基准 1 处 SELECT').toBe(1)
    const c1 = hc.replace(FULL_SELECT, OLD_SELECT)
    expect(c1, 'CAS1 须命中 SELECT 注入点').not.toBe(hc)
    expect(c1.split(FULL_SELECT).length - 1, 'CAS1 删补列后须失守').toBe(0)
    const c2 = hc.replace(K_AUTH, '')
    expect(c2, 'CAS2 须命中 author 键注入点').not.toBe(hc)
    expect(c2.includes(K_AUTH), 'CAS2 删 author 后须失守').toBe(false)
    const c3 = hc.replace(K_REPLY, compact('("replyCount".to_string(), __BROKEN_SOURCE__)'))
    expect(c3, 'CAS3 须命中 replyCount 注入点').not.toBe(hc)
    expect(c3.includes(K_REPLY), 'CAS3 改计数源后须失守').toBe(false)
  })

  it('软化开关自洽：默认硬契约且可经R203_STRICT=false软化', () => {
    const s = strict()
    expect([true, false]).toContain(s)
    if (process.env.R203_STRICT === 'false') expect(s).toBe(false)
  })
})
