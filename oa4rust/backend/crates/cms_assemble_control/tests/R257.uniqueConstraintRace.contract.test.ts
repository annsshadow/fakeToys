// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R257 A 类：design_appdict_create_u3 用「SELECT 查重 + 裸 INSERT」实现唯一性，
// 但业务键 (app_info_flag, app_dict_flag, path_levels) 在 023 建表中无 UNIQUE：
// 两并发管理员请求各自 SELECT 查重（看不到对方未提交行）均通过，各自
// Uuid::new_v4() 主键不同故不冲突，插入两条活动重复行，读取端返回重复数据。
// 本测试编码 why：查重+插入必须原子化（同文件权威 INSERT ... SELECT ... WHERE NOT EXISTS），
// 并用 inserted 行数兜底；权威参照、路由门禁、业务字段绑定与既往修复不得回退。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const SELF = resolve(import.meta.dirname, 'R257.uniqueConstraintRace.contract.test.ts')
const read = (p: string): string => readFileSync(p, 'utf8')

const lib = read(LIB)
const routes = read(ROUTES)

// 从函数签名切到下一个 fn / #[axum] 属性，保证断言只作用于目标函数体，
// 避免全文件计数导致恒真。
function fnBody(src: string, signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) return ''
  const tail = src.slice(start + signature.length)
  const nextFn = tail.search(/(?:pub\s+)?async\s+fn\s+|\bfn\s+|#\[axum::debug_handler\]/)
  return nextFn < 0 ? tail : tail.slice(0, nextFn)
}

const createBody = fnBody(lib, 'pub async fn design_appdict_create_u3(')
const cipherBody = fnBody(lib, 'async fn u3_cipher_upsert(')

describe('R257: design_appdict_create_u3 业务键无 UNIQUE，SELECT 查重 + 裸 INSERT 存在并发重复竞态', () => {

  it('A: design_appdict_create_u3 的 INSERT 必须原子防重（WHERE NOT EXISTS，当前裸 VALUES → RED）', () => {
    // 缺陷现状：SELECT 查重后裸 INSERT ... VALUES，主键为随机 uuid，并发下产生重复行。
    // 合法修法：复用同文件权威 INSERT ... SELECT ... WHERE NOT EXISTS 原子写法。
    const hasInsert = /INSERT\s+INTO\s+x_cms_surface_appdict/.test(createBody)
    const atomic = /INSERT\s+INTO\s+x_cms_surface_appdict[\s\S]*?WHERE\s+NOT\s+EXISTS/.test(createBody)
    const naked = /INSERT\s+INTO\s+x_cms_surface_appdict[\s\S]{0,240}?VALUES\s*\(/.test(createBody)
    expect(createBody.length > 0 && hasInsert && atomic && !naked).toBe(true)
  })

  it('B: 并发兜底 inserted 行数检查存在（inserted==0 → appdict data already exists，当前无 → RED）', () => {
    // 仅靠 SELECT 查重不足以防并发；原子 INSERT 后须按 inserted 行数判定是否被抢占。
    const letInserted = /\blet\s+inserted\s*=/.test(createBody)
    const countCheck = /\binserted\s*(?:>|==|<=|<|!=)\s*\d/.test(createBody)
    const friendlyError = createBody.includes('appdict data already exists')
    expect(createBody.length > 0 && letInserted && countCheck && friendlyError).toBe(true)
  })

  it('C: 同文件权威参照逐字仍在（NOT EXISTS 防并发重复注释 + 原子 INSERT + 合法 ON CONFLICT(id)）', () => {
    expect(lib.includes('行不存在则插入；NOT EXISTS 防并发重复')).toBe(true)
    expect(lib.includes('WHERE NOT EXISTS (SELECT 1 FROM x_cms_surface_appdict WHERE {})')).toBe(true)
    expect(lib.includes('SELECT gen_random_uuid()::text, $1::varchar')).toBe(true)
    expect(lib.includes('ON CONFLICT (id) DO UPDATE SET data_value = $2')).toBe(true)
  })

  it('CAS1: POST /api/design/appdict 生产路由仍在（修法不得删路由）', () => {
    expect(routes.includes('.route("/api/design/appdict", post(design_appdict_create_u3))')).toBe(true)
  })

  it('CAS2: 业务字段与绑定语义保留（五个字段 + person_unique + 管理门禁）', () => {
    const fields = ['app_info_flag', 'app_dict_flag', 'path_levels', 'data_value', 'creator']
    expect(createBody.length > 0).toBe(true)
    expect(fields.every((f) => createBody.includes(f))).toBe(true)
    expect(createBody.includes('person_unique')).toBe(true)
    expect(createBody.includes('u2_require_admin(&pool, &session).await?;')).toBe(true)
  })

  it('CAS3: 既往 A 类修复不回退（R249 保序去重 + R254 ON CONFLICT(id)）', () => {
    expect(lib.includes('person_ids.retain(|pid| seen.insert(pid.clone()));')).toBe(true)
    expect(lib.includes('let mut seen = std::collections::HashSet::new();')).toBe(true)
    expect(cipherBody.includes('ON CONFLICT (id) DO UPDATE SET cipher_text = $2, person_id = $3, create_time = NOW()')).toBe(true)
  })

  it('CAS4: 测试自身无真值（口令/私钥/带密码连接串/真实域名）', () => {
    const selfText = read(SELF)
    const hasCred = /postgres:\/\/[^@\s]+:[^@\s]+@(?:[a-z0-9-]+\.)+[a-z]{2,}/i.test(selfText)
    const hasKey = /BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY/.test(selfText)
    const hasAssign = /\b(?:API_KEY|SECRET|PASSWORD|TOKEN)\s*=\s*["'][^"']{16,}["']/.test(selfText)
    expect(hasCred || hasKey || hasAssign).toBe(false)
  })
})
