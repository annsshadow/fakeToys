// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R126 BBS主列表计数键结构错配修复契约（test-first）。
 * 前端 BBSForum.vue:97-98/:154-155 读 topic.replyCount/topic.viewCount（?? 0 兜底），
 * 但 bbs_assemble_control/src/lib.rs:90-98 TopicRow 无此二字段、:124-137 row_to_topic 不映射、
 * 主列表五处 handler 的 SELECT 未取 reply_count/view_count，故计数恒显示 0。
 * DDL 007_bbs_tables.sql:27-28 bbs_subject_info 确有 reply_count/view_count INTEGER DEFAULT 0，
 * 021_fix_bbs_table_names.sql:15-17 将其重命名为 x_bbs_topic。
 * 诚实降级：全库无 UPDATE x_bbs_topic SET reply_count/view_count 递增，值域恒 0；
 * 补齐后主列表初始仍显示 0，递增属后续独立产品决策。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const DDL007 = resolve(import.meta.dirname, '../../../migrations/007_bbs_tables.sql')
const DDL021 = resolve(import.meta.dirname, '../../../migrations/021_fix_bbs_table_names.sql')
const VUE = resolve(import.meta.dirname, '../../../../frontend/apps/desktop/src/views/BBSForum.vue')

const strict = () => process.env.R126_STRICT !== 'false' && (globalThis as any).__R126_STRICT__ !== false
const lib = () => readFileSync(LIB, 'utf8')
const compact = (s: string) => s.replace(/\s+/g, '')

const SELECT_NEEDLE = compact(
  'SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic'
)
const RE_RENAME = '#[serde(rename = "replyCount")]'
const VIEW_RENAME = '#[serde(rename = "viewCount")]'
const TRYGET_NEEDLE = compact(
  'reply_count: row.try_get::<_, i32>("reply_count").unwrap_or(0), view_count: row.try_get::<_, i32>("view_count").unwrap_or(0),'
)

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

function structBody(): string {
  const src = lib()
  const s = src.indexOf('pub struct TopicRow {')
  expect(s, 'TopicRow 结构须可定位').toBeGreaterThanOrEqual(0)
  return src.slice(s, src.indexOf('}', s) + 1)
}

function rowToTopicBody(): string {
  const src = lib()
  const s = src.indexOf('fn row_to_topic(')
  expect(s, 'row_to_topic 须可定位').toBeGreaterThanOrEqual(0)
  return src.slice(s, src.indexOf('}', src.indexOf('TopicRow {', s)) + 1)
}

function cellExpr(key: 'replyCount' | 'viewCount'): string {
  const src = readFileSync(VUE, 'utf8')
  const m = src.match(new RegExp('topic\\.' + key + '\\s*\\?\\?\\s*0'))
  expect(m, '视图 topic.' + key + ' ?? 0 表达式须可定位').not.toBeNull()
  return m![0]
}
function render(key: 'replyCount' | 'viewCount', topic: any): number {
  return new Function('topic', 'return ' + cellExpr(key))(topic) as number
}

describe('R126 BBS主列表计数键结构错配修复', () => {
  it('DDL真列交叉核对：x_bbs_topic 有 reply_count/view_count INTEGER DEFAULT 0', () => {
    const ddl = readFileSync(DDL007, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS bbs_subject_info (')
    expect(s, 'DDL 缺 bbs_subject_info 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 reply_count 真列').toMatch(/reply_count\s+INTEGER\s+DEFAULT\s+0/)
    expect(table, 'DDL 缺 view_count 真列').toMatch(/view_count\s+INTEGER\s+DEFAULT\s+0/)
    const d021 = readFileSync(DDL021, 'utf8')
    expect(d021, '021 须把 bbs_subject_info 重命名为 x_bbs_topic').toContain('ALTER TABLE bbs_subject_info RENAME TO x_bbs_topic')
  })

  it('TopicRow 含 camelCase 计数键且 row_to_topic 用 try_get 双容错', () => {
    const st = compact(structBody())
    const rt = compact(rowToTopicBody())
    if (strict()) {
      expect(st, 'TopicRow 须含 reply_count 字段').toContain('pubreply_count:i32')
      expect(st, 'TopicRow 须含 view_count 字段').toContain('pubview_count:i32')
      expect(st, 'replyCount serde rename 须存在').toContain(compact(RE_RENAME))
      expect(st, 'viewCount serde rename 须存在').toContain(compact(VIEW_RENAME))
      expect(rt, 'row_to_topic 须 try_get 容错缺列与 NULL').toContain(TRYGET_NEEDLE)
    }
  })

  it('主列表五handler六处SELECT补计数真列（含 if/else 两分支）', () => {
    const handlers = ['list_subjects_filtered', 'list_subjects_index', 'list_subjects_recommended_index', 'subject_filter_listsubjectinfo', 'subject_search']
    for (const name of handlers) {
      const h = compact(fnBody(name))
      if (strict()) expect(h, name + ' SELECT 须补 reply_count/view_count 真列').toContain(SELECT_NEEDLE)
    }
    const s = compact(fnBody('subject_filter_listsubjectinfo'))
    expect(s.split(SELECT_NEEDLE).length - 1, 'subject_filter_listsubjectinfo if/else 两分支都须补列').toBe(2)
  })

  it('前端计数渲染活断言 + 诚实值域恒0守卫（真值/兜底/无递增）', () => {
    if (strict()) {
      expect(render('replyCount', { replyCount: 7 }), '后端 replyCount 真值须渲染').toBe(7)
      expect(render('viewCount', { viewCount: 12 }), '后端 viewCount 真值须渲染').toBe(12)
      expect(render('replyCount', {}), '缺字段兜底 0').toBe(0)
      expect(render('viewCount', { viewCount: null }), 'NULL 按 ?? 语义兜底 0').toBe(0)
      const src = lib()
      expect(/UPDATE\s+x_bbs_topic\s+SET[\s\S]{0,160}(reply_count|view_count)/i.test(src), '诚实降级：全库不得有计数递增 UPDATE').toBe(false)
    }
  })

  it('双向反证/3组CAS：逐处软化断言必须失守 + 路由注册零回归', () => {
    const st = compact(structBody())
    const cs1 = st.replace('pubreply_count:i32', 'pub__absent__:i32')
    expect(cs1, 'CAS1 须命中 struct reply_count 注入点').not.toBe(st)
    expect(cs1.includes('pubreply_count:i32'), 'CAS1 删字段后须失守').toBe(false)
    const h = compact(fnBody('list_subjects_filtered'))
    const cs2 = h.replace(SELECT_NEEDLE, compact('SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic'))
    expect(cs2, 'CAS2 须命中 SELECT 注入点').not.toBe(h)
    expect(cs2.includes(SELECT_NEEDLE), 'CAS2 删列后须失守').toBe(false)
    const expr = cellExpr('replyCount')
    const cs3 = expr.replace('topic.replyCount', 'topic.__absent__')
    expect(cs3, 'CAS3 须命中前端消费点注入点').not.toBe(expr)
    expect(new Function('topic', 'return ' + cs3)({ replyCount: 7 }), 'CAS3 去真值源后须失守').toBe(0)
    const routes = compact(readFileSync(ROUTES, 'utf8'))
    expect(routes, '主列表路由路径注册零回归').toContain(compact('"/api/bbs/assemble/control/topic/filter/listsubjectinfo"'))
    expect(routes, '主列表路由handler零回归').toContain('post(crate::topic_filter_listsubjectinfo)')
  })
})

// ── R194 BBS主列表精华/置顶标签补字段（内建于R126守卫，避免新增第三文件） ──
const DDL067 = resolve(import.meta.dirname, '../../../migrations/067_bbs_u2_tables.sql')
const R194_SELECT = compact('SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic')
const R194_TOP_RENAME = '#[serde(rename = "isTop")]'
const R194_CREAM_RENAME = '#[serde(rename = "creamed")]'
const R194_TRYGET = compact('is_cream: row.try_get::<_, bool>("is_cream").unwrap_or(false), is_top: row.try_get::<_, bool>("is_top").unwrap_or(false),')

describe('R194 BBS主列表精华/置顶标签补字段', () => {
  it('DDL真列交叉核对：x_bbs_topic 有 is_top/is_cream BOOLEAN', () => {
    const d7 = readFileSync(DDL007, 'utf8')
    const s = d7.indexOf('CREATE TABLE IF NOT EXISTS bbs_subject_info (')
    const tbl = d7.slice(s, d7.indexOf(');', s))
    expect(tbl, 'DDL 缺 is_top BOOLEAN 真列').toMatch(/is_top\s+BOOLEAN\s+DEFAULT\s+FALSE/)
    const d67 = readFileSync(DDL067, 'utf8')
    expect(d67, '067 缺 is_cream BOOLEAN NOT NULL 真列').toMatch(/ADD\s+COLUMN\s+IF\s+NOT\s+EXISTS\s+"is_cream"\s+BOOLEAN\s+NOT\s+NULL\s+DEFAULT\s+false/)
  })

  it('TopicRow 含 isTop/creamed serde rename 且 row_to_topic 用 try_get bool 双容错', () => {
    if (!strict()) return
    const st = compact(structBody())
    const rt = compact(rowToTopicBody())
    expect(st, 'TopicRow 须含 isTop serde rename').toContain(compact(R194_TOP_RENAME))
    expect(st, 'TopicRow 须含 creamed serde rename(对齐前端标签)').toContain(compact(R194_CREAM_RENAME))
    expect(rt, 'row_to_topic 须 try_get bool 容错 is_top/is_cream 缺列与 NULL').toContain(R194_TRYGET)
  })

  it('主列表五handler六处 SELECT 在 view_count 后补 is_top/is_cream', () => {
    if (!strict()) return
    const handlers = ['list_subjects_filtered', 'list_subjects_index', 'list_subjects_recommended_index', 'subject_filter_listsubjectinfo', 'subject_search']
    for (const name of handlers) {
      expect(compact(fnBody(name)), name + ' SELECT 须补 is_top/is_cream').toContain(R194_SELECT)
    }
    expect(compact(fnBody('subject_filter_listsubjectinfo')).split(R194_SELECT).length - 1, '两分支各须补列').toBe(2)
  })

  it('前端精华/置顶标签消费点锁定 + R194双向反证3组CAS', () => {
    if (!strict()) return
    const src = readFileSync(VUE, 'utf8')
    expect(src, '精华标签须读 topic.creamed').toContain('v-if="topic.creamed"')
    expect(src, '置顶标签须读 topic.isTop').toContain('v-if="topic.isTop"')
    const st = compact(structBody())
    const c1 = st.replace(compact(R194_TOP_RENAME), '')
    expect(c1, 'CAS1 须命中 isTop rename').not.toBe(st)
    const rt = compact(rowToTopicBody())
    const c2 = rt.replace('is_cream:row.try_get::<_,bool>("is_cream").unwrap_or(false),', '')
    expect(c2, 'CAS2 须命中 is_cream try_get').not.toBe(rt)
    const h = compact(fnBody('list_subjects_filtered'))
    const c3 = h.replace(R194_SELECT, compact('SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count FROM x_bbs_topic'))
    expect(c3, 'CAS3 须命中新增 SELECT 列').not.toBe(h)
  })
})
