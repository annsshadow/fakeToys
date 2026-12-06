// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R265 A 类：update_control_config（PUT /api/file/assemble/control/update/control/config）
// 对 body.enabled 用 and_then(as_bool).unwrap_or(true)：字段存在但非 bool（"false"/0/null）
// 时 as_bool()→None→默认 true，管理员意图禁用却仍启用并返回 success；合法 bool false 才正确禁用。
// 本测试编码 why：字段存在但类型错配须显式拒绝（参照 attendance ControlRule.enabled: bool 强类型），
// 字段缺失仍保留默认 true；管理员门禁、其他字段默认值、写库 SQL 与既往 A 类修复不得回退。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const ATT = resolve(import.meta.dirname, '../../attendance_assemble_control/src/lib.rs')
const CMS = resolve(import.meta.dirname, '../../cms_assemble_control/src/lib.rs')
const PERSON = resolve(import.meta.dirname, '../../control/src/person.rs')
const MSG = resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs')
const SELF = resolve(import.meta.dirname, 'R265.boolParseAmbiguity.contract.test.ts')
const read = (p: string): string => readFileSync(p, 'utf8')

const lib = read(LIB)
const routes = read(ROUTES)

// 从目标函数签名切到下一处属性或 fn，保证断言只作用于该函式体，避免全文件计数恒真。
function fnBody(src: string, sig: string): string {
  const start = src.indexOf(sig)
  if (start < 0) return ''
  const tail = src.slice(start + sig.length)
  const next = tail.search(/\n\s*#\[|\n\s*(?:pub\s+)?(?:async\s+)?fn\s+/)
  return next < 0 ? tail : tail.slice(0, next)
}

const cfgBody = fnBody(lib, 'pub async fn update_control_config(')
const ds = cfgBody.indexOf('let default_storage')
// enabledZone 含 enabled 定义及其之前的存在性守卫，截至 default_storage 之前。
const enabledZone = ds > 0 ? cfgBody.slice(0, ds) : ''

describe('R265: update_control_config enabled 非 bool 静默翻转', () => {

  it('A: enabled 字段存在但非 bool 须显式拒绝（ok_or_else/BadRequest 或 is_some+is_bool+错误返回）→ RED', () => {
    const hasBool = /as_bool\(\)/.test(enabledZone) || /is_bool\(\)/.test(enabledZone)
    const reject = /ok_or_else/.test(enabledZone) || (/is_some\(\)/.test(enabledZone) && /is_bool\(\)/.test(enabledZone))
    const errSignal = /BadRequest/.test(enabledZone) || /ActionResult::error/.test(enabledZone)
    expect(hasBool && reject && errSignal,
      'enabled 字段存在但类型错配须显式拒绝，当前仅 and_then(as_bool).unwrap_or(true) 静默取默认 → RED').toBe(true)
  })

  it('B: 不得存在「字段存在但类型错配仍无守卫静默 unwrap_or(true)」→ RED', () => {
    const silent = /as_bool\(\)\s*\)\s*\.unwrap_or\(true\)/.test(enabledZone)
    const guard = /is_some\(\)/.test(enabledZone) || /is_bool\(\)/.test(enabledZone) || /match\s+body\.get/.test(enabledZone) || /ok_or_else/.test(enabledZone)
    expect(!silent || guard,
      '字段存在但非 bool 不得无存在性守卫静默取默认 true（合法缺失才可默认 true）→ RED').toBe(true)
  })

  it('C: 权威强类型参照存在（attendance ControlRule.enabled: bool）', () => {
    const ruleBody = fnBody(read(ATT), 'pub struct ControlRule {')
    expect(/pub enabled: bool/.test(ruleBody), 'attendance ControlRule 须有 pub enabled: bool 强类型字段').toBe(true)
  })

  it('CAS1: 路由 /api/file/assemble/control/update/control/config -> put(update_control_config) 保留', () => {
    expect(/\.route\s*\(\s*"\/api\/file\/assemble\/control\/update\/control\/config"\s*,\s*put\s*\(\s*update_control_config\s*\)\s*\)/.test(routes),
      'routes.rs 须保留 update_control_config 路由').toBe(true)
  })

  it('CAS2: 管理员门禁 + 其他字段默认值 + 写库 SQL/绑定保留', () => {
    expect(/is_admin\(&admin_pool, &session\.person_unique\)\.await/.test(cfgBody) && /AppError::Forbidden/.test(cfgBody),
      '管理员门禁 is_admin→Forbidden 须保留').toBe(true)
    expect(/\.and_then\(\|v\| v\.as_str\(\)\)\s*\.unwrap_or\("local"\)/.test(cfgBody),
      'defaultStorage as_str().unwrap_or("local") 须保留').toBe(true)
    expect(/\.and_then\(\|v\| v\.as_i64\(\)\)\s*\.unwrap_or\(104857600\)/.test(cfgBody),
      'maxUploadSize as_i64().unwrap_or(104857600) 须保留').toBe(true)
    expect(/UPDATE x_file_assemble_control_config SET enabled = \$1, default_storage = \$2, max_upload_size = \$3 WHERE id = 'global'/.test(cfgBody),
      '写库 UPDATE SQL 须保留').toBe(true)
    expect(/&\[\s*&enabled\.to_string\(\),\s*&default_storage,\s*&max_upload_size\.to_string\(\),/.test(cfgBody),
      '绑定参数 &enabled.to_string()/&default_storage/&max_upload_size.to_string() 须保留').toBe(true)
  })

  it('CAS3: 既往 A 类修复抽查不回退', () => {
    const cms = read(CMS)
    const att = read(ATT)
    const msg = read(MSG)
    const person = read(PERSON)
    const count = (s: string, sub: string) => s.split(sub).length - 1
    expect(count(cms, 'ON CONFLICT (id) DO UPDATE') >= 2, 'cms ON CONFLICT(id) 须保留').toBe(true)
    expect(count(cms, 'retain(|pid| seen.insert(pid.clone()))') >= 2, 'cms personIds 保序去重须保留').toBe(true)
    expect(count(cms, 'WHERE NOT EXISTS (SELECT 1 FROM x_cms_surface_appdict') >= 2, 'cms appdict 原子防重须保留').toBe(true)
    expect(count(att, 'let filter_name = shared::db::escape_like(&filter_name);') >= 2, 'attendance escape_like 两处须保留').toBe(true)
    expect(/let original_name = shared::db::escape_like\(&original_name\);/.test(cms), 'cms escape_like 须保留').toBe(true)
    expect(count(msg, 'if id_list.len() > MAX_BATCH_IDS {') >= 2, 'message idList 上限两处须保留').toBe(true)
    expect(/6\.\.=64/.test(person) && /has_letter/.test(person) && /has_digit/.test(person), 'control 密码强度校验须保留').toBe(true)
    expect(/if ext\.len\(\) > 50/.test(lib) && /extension too long \(max 50 chars\)/.test(lib), 'R263 extension 长度守卫须保留').toBe(true)
  })

  it('CAS4: 测试自身不得含密钥/口令/域名/IP/Bearer 真值', () => {
    const selfSrc = read(SELF)
    const bearer = new RegExp('Bear' + 'er\\s+[A-Za-z0-9._-]{12,}')
    const jwt = new RegExp('ey' + 'J[A-Za-z0-9_-]{8,}\\.[A-Za-z0-9_-]{8,}')
    const ipv4 = new RegExp('\\b(?:[0-9]{1,3}\\.){3}[0-9]{1,3}\\b')
    const privKey = new RegExp('BEGIN (?:RSA |EC )?' + 'PRIVATE KEY')
    const pwdConn = new RegExp('post' + 'gres://[^/\\s]+:[^@\\s]+@')
    const truthy = [bearer, jwt, ipv4, privKey, pwdConn].some((re) => re.test(selfSrc))
    expect(truthy, '测试自身不得含真值').toBe(false)
  })
})
