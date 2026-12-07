// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R280 A 类：attendance 控制规则 create/toggle 两处 enabled 用
// as_bool().unwrap_or(false) 宽松解析：传字符串 "true"/数字 1/null 时
// as_bool()→None→静默取 false，管理员启用意图反转为禁用且端点返 success。
// 本测试编码 why：字段存在但非 bool 必须显式 400，不得静默吞掉类型错配；
// 与 file R265 同型但保留 attendance 原默认 false；真值不得入库。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const read = (p: string): string => readFileSync(p, 'utf8')
const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const FILE_LIB = resolve(import.meta.dirname, '../../file_assemble_control/src/lib.rs')

// 从 pub async fn <name>( 起切到下一 pub async fn / pub fn / #[，避免全文件计数恒真。
function fnBody(src: string, name: string): string {
  const start = src.indexOf('pub async fn ' + name + '(')
  if (start < 0) return ''
  const tail = src.slice(start + 1)
  let end = tail.length
  for (const m of ['pub async fn ', 'pub fn ', '#[']) {
    const i = tail.indexOf(m)
    if (i >= 0 && i < end) end = i
  }
  return src.slice(start, start + 1 + end)
}

// match 严格解析四要素：match payload.get("enabled") + None=>false + as_bool().ok_or_else + BadRequest。
function hasStrictEnabledParse(body: string): boolean {
  const matchGet = /match\s+payload\.get\(\s*"enabled"\s*\)/.test(body)
  const noneFalse = /None\s*=>\s*false/.test(body)
  const okOrElse = /as_bool\(\)\s*\.?\s*ok_or_else/.test(body)
  const badReq = /AppError::BadRequest\(\s*"enabled must be a boolean"/.test(body)
  return matchGet && noneFalse && okOrElse && badReq
}

describe('R280 attendance 控制规则 enabled 非 bool 静默翻转（create + toggle）', () => {
  it('A(RED): create_control_rule enabled 须 match 严格解析（当前 and_then+unwrap_or(false)→RED）', () => {
    const body = fnBody(read(LIB), 'create_control_rule')
    expect(body.length > 0, '须定位 create_control_rule 函数体').toBe(true)
    expect(hasStrictEnabledParse(body),
      'create 的 enabled 须 match 严格解析 + None=>false + ok_or_else BadRequest（当前 as_bool().unwrap_or(false) 静默取 false→RED）').toBe(true)
  })

  it('B(RED): toggle_control_rule enabled 须 match 严格解析（当前 and_then+unwrap_or(false)→RED）', () => {
    const body = fnBody(read(LIB), 'toggle_control_rule')
    expect(body.length > 0, '须定位 toggle_control_rule 函数体').toBe(true)
    expect(hasStrictEnabledParse(body),
      'toggle 的 enabled 须 match 严格解析 + None=>false + ok_or_else BadRequest（保留 let enabled: bool 标注，当前裸读→RED）').toBe(true)
  })

  it('C: 权威参照 file R265 match 严格解析范式逐字保留', () => {
    const f = read(FILE_LIB)
    expect(/match\s+body\.get\("enabled"\)\s*\{/.test(f), 'file match body.get(enabled) 须保留').toBe(true)
    expect(/None\s*=>\s*true/.test(f), 'file 域默认 true 须保留').toBe(true)
    expect(/as_bool\(\)\s*\.?\s*ok_or_else/.test(f), 'file ok_or_else 须保留').toBe(true)
    expect(/AppError::BadRequest\(\s*"enabled must be a boolean"/.test(f), 'file BadRequest 须保留').toBe(true)
  })

  it('CAS1: routes.rs toggle(post/put) + create(post) 路由保留', () => {
    const r = read(ROUTES)
    expect(r.includes('.route("/api/attendance/assemble/control/rule/{id}/toggle", post(crate::toggle_control_rule))'), 'toggle post 路由').toBe(true)
    expect(r.includes('.route("/api/attendance/assemble/control/rule/{id}/toggle", put(crate::toggle_control_rule))'), 'toggle put 路由').toBe(true)
    expect(r.includes('.route("/api/attendance/assemble/control/rule/create", post(crate::create_control_rule))'), 'create post 路由').toBe(true)
  })

  it('CAS2: 两函数 require_admin_opt/字段取值/INSERT 与 UPDATE SQL 绑定/Uuid/返回体保留', () => {
    const src = read(LIB)
    const create = fnBody(src, 'create_control_rule')
    const toggle = fnBody(src, 'toggle_control_rule')
    for (const pair of [['create', create], ['toggle', toggle]] as const) {
      expect(pair[1].includes('require_admin_opt(&pool, session.as_deref())'), pair[0] + ' 管理员门禁').toBe(true)
      expect(pair[1].includes('"enabled".to_string(), Value::Bool(enabled)'), pair[0] + ' 返回体 enabled 字段').toBe(true)
    }
    expect(create.includes('"ruleName"') && create.includes('"ruleType"') && create.includes('"description"'), 'create 其它字段取值').toBe(true)
    expect(create.includes('INSERT INTO x_attendance_assemble_control_rule'), 'create INSERT 表名与列').toBe(true)
    expect(create.includes('&enabled') && create.includes('&rule_name'), 'create INSERT 绑定').toBe(true)
    expect(create.includes('Uuid::new_v4()'), 'create Uuid').toBe(true)
    expect(toggle.includes('UPDATE x_attendance_assemble_control_rule SET enabled = $1 WHERE id = $2'), 'toggle UPDATE SQL').toBe(true)
    expect(toggle.includes('&[&enabled, &id]'), 'toggle UPDATE 绑定').toBe(true)
  })

  it('CAS3: 既往 A 类修复不回退', () => {
    const att = read(LIB)
    expect(att.includes('pg_advisory_xact_lock'), 'R273 advisory lock 序号串行化').toBe(true)
    const bbs = read(resolve(import.meta.dirname, '../../bbs_assemble_control/src/u2.rs'))
    expect(bbs.includes('ON CONFLICT (topic_id, person) DO NOTHING'), 'R269 投票幂等').toBe(true)
    expect((bbs.match(/r\.get::<_, Option<String>>\("create_time"\)/g) ?? []).length >= 2, 'R271 Option create_time 容错').toBe(true)
    const cal = read(resolve(import.meta.dirname, '../../calendar_assemble_control/src/u2.rs'))
    expect(cal.includes('ON CONFLICT (code) DO NOTHING'), 'R268 code 幂等').toBe(true)
    const cms = read(resolve(import.meta.dirname, '../../cms_assemble_control/src/lib.rs'))
    expect(cms.includes('ON CONFLICT (id)'), 'cms ON CONFLICT(id)').toBe(true)
    expect(cms.includes('person_ids.retain(|pid| seen.insert(pid.clone()))'), 'cms personIds 保序去重').toBe(true)
    expect(cms.includes('WHERE NOT EXISTS (SELECT 1 FROM x_cms_surface_appdict'), 'cms appdict 原子防重').toBe(true)
    const file = read(FILE_LIB)
    expect(file.includes('if ext.len() > 50'), 'R263 extension 长度守卫').toBe(true)
    expect(file.includes('enabled must be a boolean'), 'R265 file bool 守卫').toBe(true)
    const ctrl = read(resolve(import.meta.dirname, '../../control/src/person.rs'))
    expect(ctrl.includes('if !(6..=64).contains(&pw_len)'), 'R261 密码强度').toBe(true)
    expect((att.match(/escape_like\(&filter_name\)/g) ?? []).length >= 2, 'attendance escape_like 两处').toBe(true)
    const msg = read(resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs'))
    expect((msg.match(/if id_list\.len\(\) > MAX_BATCH_IDS \{/g) ?? []).length >= 2, 'message idList 上限两处').toBe(true)
  })

  it('CAS4: 测试自身无真值', () => {
    const self = read(resolve(import.meta.dirname, 'R280.enabledBoolParse.contract.test.ts'))
    const secretish = /(postgres|mysql|mongodb):\/\/[^\s']+:[^\s']+@|Bearer\s+[A-Za-z0-9._-]{20,}|(password|secret|token)\s*[=:]\s*['"]?[A-Za-z0-9]{12,}|-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/
    expect(secretish.test(self), '测试文件不得含真值连接串/口令/token/私钥/Bearer').toBe(false)
  })
})
