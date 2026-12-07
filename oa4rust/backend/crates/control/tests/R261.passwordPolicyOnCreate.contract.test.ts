// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R261 A 类：control 管理员创建账户端点 POST /api/person（person::create）对 password
// 仅做 is_empty() 判空，1 字符弱密码即可创建账户；项目其它密码入口（personal 的
// regist / password / reset）均强制 6..=64 且含字母与数字的强度规则，唯此遗漏。
// 本测试编码 why：创建入口必须与其它入口同规——强度校验须独立于判空、在 hash_password
// 之前生效；权威参照、既有语义（路由/判空/查重/哈希/INSERT）与既往 A 类修复不得回退。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const PERSON = resolve(import.meta.dirname, '../src/person.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const RESET = resolve(import.meta.dirname, '../../personal/src/reset.rs')
const REGIST = resolve(import.meta.dirname, '../../personal/src/regist.rs')
const PWD = resolve(import.meta.dirname, '../../personal/src/password.rs')
const CMS = resolve(import.meta.dirname, '../../cms_assemble_control/src/lib.rs')
const ATT = resolve(import.meta.dirname, '../../attendance_assemble_control/src/lib.rs')
const MSG = resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs')
const SELF = resolve(import.meta.dirname, 'R261.passwordPolicyOnCreate.contract.test.ts')
const read = (p: string): string => readFileSync(p, 'utf8')

const person = read(PERSON)
const routes = read(ROUTES)

// 从目标函数签名切到下一处属性或 fn，保证断言只作用于该函式体，避免全文件计数恒真。
function fnBody(src: string, sig: string): string {
  const start = src.indexOf(sig)
  if (start < 0) return ''
  const tail = src.slice(start + sig.length)
  const next = tail.search(/\n\s*#\[|\n\s*(?:pub\s+)?(?:async\s+)?fn\s+/)
  return next < 0 ? tail : tail.slice(0, next)
}

const createBody = fnBody(person, 'pub async fn create(')

describe('R261: control 管理员创建账户 password 无强度校验（弱密码可创建）', () => {

  it('A: create 必须对 password 施加强度校验（6..=64 + 字母 + 数字，或复用 is_password_acceptable）→ RED', () => {
    const hasAcceptable = /is_password_acceptable\s*\(/.test(createBody)
    const hasRange = /6\.\.=64/.test(createBody)
    const hasLetter = /is_alphabetic\(\)|has_letter/.test(createBody)
    const hasDigit = /is_numeric\(\)|has_digit/.test(createBody)
    const strength = hasAcceptable || (hasRange && hasLetter && hasDigit)
    expect(strength, 'create 必须对 password 施加强度校验，当前仅 is_empty() → RED').toBe(true)
  })

  it('B: password 判据不能只有 is_empty()，强度校验须独立于判空 → RED', () => {
    const strengthOnPwd =
      /is_password_acceptable\s*\(\s*&\s*req\.password\s*\)/.test(createBody) ||
      /req\.password\.chars\(\)/.test(createBody) ||
      /6\.\.=64/.test(createBody)
    const emptyOnly = /req\.password\.is_empty\(\)/.test(createBody) && !strengthOnPwd
    expect(!emptyOnly, 'password 不能仅有 is_empty() 判空，须有独立强度校验 → RED').toBe(true)
  })

  it('C: 权威参照存在且被其它密码入口使用（reset 定义 + regist 调用 + 6..=64 规则）', () => {
    const reset = read(RESET)
    const regist = read(REGIST)
    const pwd = read(PWD)
    expect(/pub fn is_password_acceptable\s*\(\s*password:\s*&str\s*\)\s*->\s*bool/.test(reset),
      'reset.rs 须有权威 is_password_acceptable').toBe(true)
    expect(/is_password_acceptable\s*\(\s*&\s*req\.password\s*\)/.test(regist),
      'regist.rs 须调用 is_password_acceptable').toBe(true)
    const rule = (s: string) => /6\.\.=64/.test(s) && /is_alphabetic\(\)/.test(s) && /is_numeric\(\)/.test(s)
    expect(rule(reset) || rule(pwd), '权威 6..=64 + 字母 + 数字规则须逐字存在').toBe(true)
  })

  it('CAS1: 路由 /api/person -> post(person::create) 保留', () => {
    expect(/\.route\s*\(\s*"\/api\/person"\s*,\s*post\s*\(\s*person::create\s*\)\s*\)/.test(routes),
      'routes.rs 须保留 .route("/api/person", post(person::create))').toBe(true)
  })

  it('CAS2: create 的判空/长度上限/查重/hash_password/INSERT 语义逐字保留', () => {
    expect(/req\.unique_id\.trim\(\)\.is_empty\(\)\s*\|\|\s*req\.name\.trim\(\)\.is_empty\(\)\s*\|\|\s*req\.password\.is_empty\(\)/.test(createBody),
      'unique_id/name/password 判空须保留').toBe(true)
    expect(/req\.unique_id\.len\(\)\s*>\s*255\s*\|\|\s*req\.name\.len\(\)\s*>\s*255/.test(createBody),
      '长度上限 255 校验须保留').toBe(true)
    expect(/SELECT 1 FROM auth_person WHERE unique_id = \$1 AND deleted_at IS NULL/.test(createBody),
      'unique_id 查重 query_one 须保留').toBe(true)
    expect(/auth::password::hash_password\s*\(\s*&\s*req\.password\s*\)/.test(createBody),
      'hash_password 须保留').toBe(true)
    expect(/INSERT INTO auth_person\s*\(/.test(createBody), 'INSERT INTO auth_person 须保留').toBe(true)
  })

  it('CAS3: 既往 A 类修复抽查不回退', () => {
    const cms = read(CMS)
    const att = read(ATT)
    const msg = read(MSG)
    expect(/INSERT INTO x_cms_document_cipher[\s\S]{0,400}?ON CONFLICT \(id\) DO UPDATE/.test(cms),
      'cms ON CONFLICT(id) 须保留').toBe(true)
    expect(/let mut seen = std::collections::HashSet::new\(\);[\s\S]{0,120}?\.retain\(\|pid\| seen\.insert\(pid\.clone\(\)\)\)/.test(cms),
      'cms personIds 保序去重须保留').toBe(true)
    expect(/WHERE NOT EXISTS \(SELECT 1 FROM x_cms_surface_appdict/.test(cms),
      'cms appdict WHERE NOT EXISTS 原子防重须保留').toBe(true)
    const count = (s: string, sub: string) => s.split(sub).length - 1
    expect(count(att, 'let filter_name = shared::db::escape_like(&filter_name);') >= 2,
      'attendance escape_like shadow 两处须保留').toBe(true)
    expect(/let original_name = shared::db::escape_like\(&original_name\);/.test(cms),
      'cms escape_like shadow 须保留').toBe(true)
    expect(count(msg, 'if id_list.len() > MAX_BATCH_IDS {') >= 2,
      'message idList 上限守卫两处须保留').toBe(true)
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
