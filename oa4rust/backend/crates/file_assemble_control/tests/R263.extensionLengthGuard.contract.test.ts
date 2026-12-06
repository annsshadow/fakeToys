// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R263 A 类：附件上传端点 POST /api/attachment/upload/folder/{folderId}
// （attachment_upload_folder_folderId）对 ext 无长度校验：mime 白名单之外由用户可控
// 文件名后缀决定 ext，>50 字符撞 FILE_FILE.extension VARCHAR(50) 触发 PG 22001，
// 而 shared::db::classify_query_error 不把 22001 列为可重试 → AppError::Internal → HTTP 500。
// 本测试编码 why：入口须在写库前对 ext 施加长度守卫（与 program_init secret / control
// unique_id 同范式），把内部 500 变成可控错误；白名单、SQL、绑定参数与既往修复不得回退。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const MIG = resolve(import.meta.dirname, '../../../migrations/008_file_tables.sql')
const SHARED_DB = resolve(import.meta.dirname, '../../shared/src/db/mod.rs')
const PROGINIT = resolve(import.meta.dirname, '../../program_init/src/lib.rs')
const PERSON = resolve(import.meta.dirname, '../../control/src/person.rs')
const CMS = resolve(import.meta.dirname, '../../cms_assemble_control/src/lib.rs')
const ATT = resolve(import.meta.dirname, '../../attendance_assemble_control/src/lib.rs')
const MSG = resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs')
const SELF = resolve(import.meta.dirname, 'R263.extensionLengthGuard.contract.test.ts')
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

const uploadBody = fnBody(lib, 'pub async fn attachment_upload_folder_folderId(')
const extStart = uploadBody.indexOf('let ext =')
const execStart = uploadBody.indexOf('client.execute')
const guardZone = extStart >= 0 && execStart > extStart ? uploadBody.slice(extStart, execStart) : ''

describe('R263: 附件上传 extension 超长无守卫（>50 → PG 22001 → 500）', () => {

  it('A: ext 计算后、client.execute 前须有 ext 长度守卫（>50 + 错误返回）→ RED', () => {
    const lenCheck = /(?:ext\.len\(\)|ext\.chars\(\)\.count\(\))\s*>\s*50/.test(guardZone)
    const errBranch = /return Ok\(Json\(ActionResult::error|AppError::BadRequest/.test(guardZone)
    expect(lenCheck && errBranch,
      'ext 定义后、INSERT 前须有 ext.len()>50 守卫并返回错误，当前无 → RED').toBe(true)
  })

  it('B: 权威约束成立（FILE_FILE.extension VARCHAR(50) + 22001 非可重试）', () => {
    const mig = read(MIG)
    const shared = read(SHARED_DB)
    expect(/extension\s+VARCHAR\(50\)/.test(mig), '008 migration 须有 extension VARCHAR(50)').toBe(true)
    const retryFn = fnBody(shared, 'fn sqlstate_is_retryable(')
    expect(!/22001/.test(retryFn), '22001 不得列入可重试 SQLSTATE').toBe(true)
    expect(/AppError::Internal/.test(shared), '非可重试错误须映射为 Internal(500)').toBe(true)
  })

  it('C: 同范式长度守卫权威参照存在（program_init secret / control unique_id）', () => {
    const proginit = read(PROGINIT)
    const person = read(PERSON)
    expect(/req\.secret\.len\(\)\s*>\s*1024/.test(proginit),
      'program_init 须有 secret.len() > 1024 守卫').toBe(true)
    expect(/secret too long \(max 1024 chars\)/.test(proginit),
      'program_init 须返回 secret too long 错误').toBe(true)
    expect(/req\.unique_id\.len\(\)\s*>\s*255\s*\|\|\s*req\.name\.len\(\)\s*>\s*255/.test(person),
      'control person 须有 unique_id/name 255 上限守卫').toBe(true)
  })

  it('CAS1: 路由 /api/attachment/upload/folder/{folderId} -> post(attachment_upload_folder_folderId) 保留', () => {
    expect(/\.route\s*\(\s*"\/api\/attachment\/upload\/folder\/\{folderId\}"\s*,\s*post\s*\(\s*crate::attachment_upload_folder_folderId\s*\)\s*\)/.test(routes),
      'routes.rs 须保留上传路由').toBe(true)
  })

  it('CAS2: MIME 白名单五分支 + INSERT extension 列 + &ext 绑定逐字保留', () => {
    const pairs = [
      ['image/jpeg', 'jpg'],
      ['image/png', 'png'],
      ['image/gif', 'gif'],
      ['application/pdf', 'pdf'],
      ['text/plain', 'txt'],
    ]
    for (const pair of pairs) {
      const re = new RegExp('"' + pair[0] + '"\\s*=>\\s*"' + pair[1] + '"')
      expect(re.test(uploadBody), 'MIME ' + pair[0] + ' -> ' + pair[1] + ' 须保留').toBe(true)
    }
    expect(/INSERT INTO FILE_FILE\s*\(/.test(uploadBody) && /extension/.test(uploadBody),
      'INSERT FILE_FILE 的 extension 列须保留').toBe(true)
    expect(/&\[&id,\s*&name,\s*&sess\.person_unique,\s*&folder_id,\s*&ref_type,\s*&ext,/.test(uploadBody),
      '&ext 绑定参数须保留').toBe(true)
  })

  it('CAS3: 既往 A 类修复抽查不回退', () => {
    const cms = read(CMS)
    const att = read(ATT)
    const msg = read(MSG)
    const person = read(PERSON)
    const count = (s: string, sub: string) => s.split(sub).length - 1
    expect(count(cms, 'ON CONFLICT (id) DO UPDATE') >= 2, 'cms ON CONFLICT(id) 须保留').toBe(true)
    expect(count(cms, 'retain(|pid| seen.insert(pid.clone()))') >= 2,
      'cms personIds 保序去重须保留').toBe(true)
    expect(count(cms, 'WHERE NOT EXISTS (SELECT 1 FROM x_cms_surface_appdict') >= 2,
      'cms appdict WHERE NOT EXISTS 原子防重须保留').toBe(true)
    expect(count(att, 'let filter_name = shared::db::escape_like(&filter_name);') >= 2,
      'attendance escape_like shadow 两处须保留').toBe(true)
    expect(/let original_name = shared::db::escape_like\(&original_name\);/.test(cms),
      'cms escape_like shadow 须保留').toBe(true)
    expect(count(msg, 'if id_list.len() > MAX_BATCH_IDS {') >= 2,
      'message idList 上限守卫两处须保留').toBe(true)
    expect(/6\.\.=64/.test(person) && /has_letter/.test(person) && /has_digit/.test(person),
      'control 创建账户密码强度校验须保留').toBe(true)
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
