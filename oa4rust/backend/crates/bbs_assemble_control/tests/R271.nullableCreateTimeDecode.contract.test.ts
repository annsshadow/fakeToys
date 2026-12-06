// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R271 RED：BBS「我的主题/我的回复」列表 create_time 可空解码契约（test-first）。
 * u2.rs::u2_my_subject_list / u2_my_reply_list 序列化 createTime 字段用
 * Value::String(r.get::<String>("create_time"))，遇 NULL 行 panic → HTTP 500。
 * 007_bbs_tables.sql:31 create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP 无 NOT NULL；
 * bbs/tests/nullable_create_time.rs:8 明确往 x_bbs_topic 种 NULL/有值两行——NULL 真实存在。
 * 同函数 content/creator/forum_id/topic_id 已用 get::<_, Option<String>>+map+unwrap_or 容错，
 * 同 crate lib.rs:130-147 亦为权威 Option 解码范式，唯 createTime 两处遗漏。
 *  GREEN 修法：两处改 r.get::<_, Option<String>>("create_time").map(Value::String).unwrap_or(Value::Null)。
 * SQL/字段绑定/路由/page_window/返回体不动。本测试只读源码，不写真值、不提交、不部署。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const U2 = resolve(import.meta.dirname, '../src/u2.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const DDL007 = resolve(import.meta.dirname, '../../../migrations/007_bbs_tables.sql')
const NULLTEST = resolve(import.meta.dirname, '../../bbs/tests/nullable_create_time.rs')
const CMS = resolve(import.meta.dirname, '../../cms_assemble_control/src/lib.rs')
const CAL_U2 = resolve(import.meta.dirname, '../../calendar_assemble_control/src/u2.rs')
const FILE_LIB = resolve(import.meta.dirname, '../../file_assemble_control/src/lib.rs')
const CTRL = resolve(import.meta.dirname, '../../control/src/person.rs')
const ATT = resolve(import.meta.dirname, '../../attendance_assemble_control/src/lib.rs')
const MSG = resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs')
const SELF = resolve(import.meta.dirname, 'R271.nullableCreateTimeDecode.contract.test.ts')

const compact = (s: string) => s.replace(/\s+/g, '')
// Rust 字符串跨行拼接用反斜杠续行，compact 后仍残留 \，SQL 断言须剥离
const cNoSlash = (s: string) => compact(s).replace(/\\/g, '')
const text = (p: string) => readFileSync(p, 'utf8')

function fnBody(src: string, marker: string): string {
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

// 当前缺陷形态（compact 后）：createTime 字段裸 Value::String(r.get(...))
const BAD_CREATE_RE = /createTime"\.to_string\(\),Value::String\(r\.get\("create_time"\)\)/
// 期望修复形态：Option<String> + map(Value::String) + unwrap_or(_default|_else)?
const OPT_CREATE = '("createTime".to_string(),r.get::<_,Option<String>>("create_time")'
const NULLABLE_RE = /createTime"\.to_string\(\),r\.get::<_,Option<String>>\("create_time"\)\.map\(Value::String\)\.unwrap_or(_default|_else)?\(/
function expectNullableCreate(body: string, label: string) {
  const c = compact(body)
  expect(c, label + ' createTime 不得裸 Value::String(r.get)').not.toMatch(BAD_CREATE_RE)
  expect(c, label + ' createTime 须 get::<_, Option<String>>("create_time")').toContain(OPT_CREATE)
  expect(c, label + ' createTime 须 map(Value::String).unwrap_or 兜底').toMatch(NULLABLE_RE)
}

describe('R271 BBS我的列表 create_time NULL 容错解码', () => {
  it('A(RED) u2_my_subject_list create_time NULL 须容错解码', () => {
    expectNullableCreate(fnBody(text(U2), 'pub async fn u2_my_subject_list('), 'subject')
  })

  it('B(RED) u2_my_reply_list create_time NULL 须容错解码', () => {
    expectNullableCreate(fnBody(text(U2), 'pub async fn u2_my_reply_list('), 'reply')
  })

  it('C 可空性与权威参照（007 可空 / 同 crate Option 解码 / NULL 行现实存在）', () => {
    const ddl = text(DDL007)
    const line = ddl.split('\n').find(l => /create_time\s+TIMESTAMP/.test(l))!
    expect(line, '007:31 create_time TIMESTAMP 真列').toMatch(/create_time\s+TIMESTAMP/)
    expect(line, '007 create_time 可空（无 NOT NULL）').not.toMatch(/NOT\s+NULL/)
    expect(line, '007 create_time 有默认 CURRENT_TIMESTAMP').toMatch(/DEFAULT\s+CURRENT_TIMESTAMP/)
    const lib = compact(text(LIB))
    expect(lib, '同 crate lib.rs 权威 Option 解码').toContain('get::<_,Option<String>>("create_time")')
    expect(lib, 'lib.rs unwrap_or_default 兜底').toContain('unwrap_or_default()')
    const nt = text(NULLTEST)
    expect(nt, 'NULL 行现实存在注释').toContain('种 NULL/有值两行')
  })

  it('CAS1 两 my 列表路由注册零回归', () => {
    const routes = compact(text(ROUTES))
    expect(routes, 'subject my 路由').toContain('put(u2::u2_my_subject_list)')
    expect(routes, 'reply my 路由').toContain('put(u2::u2_my_reply_list)')
  })

  it('CAS2 两函数 SQL SELECT / page_window / COUNT 零改', () => {
    const subj = compact(fnBody(text(U2), 'pub async fn u2_my_subject_list('))
    const reply = compact(fnBody(text(U2), 'pub async fn u2_my_reply_list('))
    const subjN = cNoSlash(fnBody(text(U2), 'pub async fn u2_my_subject_list('))
    const replyN = cNoSlash(fnBody(text(U2), 'pub async fn u2_my_reply_list('))
    const subjSql = cNoSlash('SELECT id, title, content, creator, forum_id, create_time::text AS create_time FROM x_bbs_topic WHERE deleted_at IS NULL AND (creator = $1 OR author_id = $1) ORDER BY create_time DESC LIMIT $2 OFFSET $3')
    const replySql = cNoSlash('SELECT id, topic_id, content, creator, create_time::text AS create_time FROM x_bbs_reply WHERE deleted_at IS NULL AND (creator = $1 OR author_id = $1) ORDER BY create_time DESC LIMIT $2 OFFSET $3')
    const subjCnt = cNoSlash('SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND (creator = $1 OR author_id = $1)')
    expect(subjN, 'subject SELECT 零改').toContain(subjSql)
    expect(replyN, 'reply SELECT 零改').toContain(replySql)
    expect(subj, 'subject COUNT 零改').toContain(subjCnt)
    expect(subj, 'subject page_window 零改').toContain('shared::response::page_window(page,count)?')
    expect(reply, 'reply page_window 零改').toContain('shared::response::page_window(page,count)?')
  })

  it('CAS3 既往 A 类修复不回退', () => {
    const bbs = compact(text(U2))
    expect(bbs, 'R269 投票幂等 ON CONFLICT(topic_id,person)').toContain('ONCONFLICT(topic_id,person)DONOTHING')
    expect(bbs, 'R269 inserted>0 守卫').toContain('ifinserted>0')
    const cal = compact(text(CAL_U2))
    expect(cal, 'R268 ON CONFLICT(code)').toContain('ONCONFLICT(code)DONOTHING')
    expect(cal, 'R268 inserted==0 兜底').toContain('ifinserted==0')
    const cms = compact(text(CMS))
    expect(cms, 'CMS ON CONFLICT(id)').toContain('ONCONFLICT(id)DOUPDATE')
    expect(cms, 'CMS personIds 保序去重').toContain('retain(|pid|seen.insert(pid.clone()))')
    expect(cms, 'CMS appdict WHERE NOT EXISTS').toContain('WHERENOTEXISTS(SELECT1FROMx_cms_surface_appdict')
    expect(cms, 'CMS escape_like').toContain('shared::db::escape_like(&original_name)')
    const file = compact(text(FILE_LIB))
    expect(file, 'R263 extension 长度守卫').toContain('ifext.len()>50')
    const person = compact(text(CTRL))
    expect(person, 'R261 密码强度').toContain('if!(6..=64).contains(&pw_len)||!has_letter||!has_digit')
    const att = compact(text(ATT))
    expect(att.split('shared::db::escape_like(&filter_name)').length - 1, 'attendance escape_like 两处').toBeGreaterThanOrEqual(2)
    const msg = compact(text(MSG))
    expect(msg.split('ifid_list.len()>MAX_BATCH_IDS{').length - 1, 'message idList 上限两处').toBeGreaterThanOrEqual(2)
  })

  it('CAS4 测试自身无真值', () => {
    const self = text(SELF)
    expect(self, '不得含 Bearer 令牌').not.toMatch(/Bearer\s+[A-Za-z0-9._-]{8,}/)
    expect(self, '不得含带口令连接串').not.toMatch(/postgres:\/\/[^\s'"]+:[^\s'"]+@/)
    expect(self, '不得含真实公网 IP').not.toMatch(/\b(?:\d{1,3}\.){3}\d{1,3}\b/)
    expect(self, '不得含私钥头').not.toMatch(/-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/)
    expect(self, '不得含真实域名').not.toMatch(/[A-Za-z0-9-]+\.(?:com|cn|net|org)\b/)
  })
})
