// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R254 A 类：CMS 文档加密 upsert 用 ON CONFLICT (doc_id) 作冲突目标，
// 但 x_cms_document_cipher.doc_id 只有普通索引、无 UNIQUE 约束
// （023 建表 doc_id 非 UNIQUE；全 backend .sql 无后续 ALTER 补 UNIQUE）。
// PostgreSQL 对非唯一列做 ON CONFLICT 目标会在运行期报 42P10（no unique
// constraint matching the ON CONFLICT specification），经 internal_with_source
// 包装后返回 500 —— 发布加密链路整体不可用。
// 本测试编码 why：冲突目标必须落在有唯一性的列上（确定性 id + ON CONFLICT(id)），
// 或改用 SELECT-then-UPDATE/INSERT；权威参照与路由门禁、既往修复不得回退。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const MIG023 = resolve(import.meta.dirname, '../../../migrations/023_create_cms_assemble_tables.sql')
const MIG024 = resolve(import.meta.dirname, '../../../migrations/024_create_gap_closure_tables.sql')
const ATT_LIB = resolve(import.meta.dirname, '../../attendance_assemble_control/src/lib.rs')
const MSG_LIB = resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs')
const SELF = resolve(import.meta.dirname, 'R254.onConflictTargetValid.contract.test.ts')
const read = (p: string): string => readFileSync(p, 'utf8')

const lib = read(LIB)
const routes = read(ROUTES)
const att = read(ATT_LIB)
const msg = read(MSG_LIB)

// 从签名切到下一个 fn / #[axum] 属性，保证断言只作用于目标函数体。
function fnBody(src: string, signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) return ''
  const tail = src.slice(start + signature.length)
  const nextFn = tail.search(/(?:pub\s+)?async\s+fn\s+|\bfn\s+|#\[axum::debug_handler\]/)
  return nextFn < 0 ? tail : tail.slice(0, nextFn)
}

function tableDef(src: string, signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) return ''
  const end = src.indexOf(');', start)
  return end < 0 ? src.slice(start) : src.slice(start, end + 2)
}

const upsertBody = fnBody(lib, 'async fn u3_cipher_upsert(')
const corrBody = fnBody(lib, 'pub async fn correlation_update_u3(')
const cipherTable = tableDef(read(MIG023), 'CREATE TABLE IF NOT EXISTS x_cms_document_cipher (')
const viewTable = tableDef(read(MIG024), 'CREATE TABLE IF NOT EXISTS x_cms_document_view_count (')

describe('R254: CMS ON CONFLICT 目标列必须有 UNIQUE（否则 PG 42P10 → 500）', () => {

  it('A: u3_cipher_upsert 不得用无唯一性的 doc_id 作 ON CONFLICT 目标（RED）', () => {
    // 缺陷现状：ON CONFLICT (doc_id) + gen_random_uuid()::text 随机 id。
    // 合法修法二选一：① 确定性 id + ON CONFLICT(id)；② SELECT-then-UPDATE/INSERT。
    const badTarget = /ON\s+CONFLICT\s*\(\s*doc_id\s*\)/.test(upsertBody)
    const deterministicId =
      /ON\s+CONFLICT\s*\(\s*id\s*\)/.test(upsertBody) &&
      !/gen_random_uuid\s*\(\)\s*::\s*text/.test(upsertBody)
    const selectThenWrite =
      /\bSELECT\b/.test(upsertBody) &&
      (/\bINSERT\b/.test(upsertBody) || /\bUPDATE\b/.test(upsertBody))
    expect(
      upsertBody.length > 0 && !badTarget && (deterministicId || selectThenWrite)
    ).toBe(true)
  })

  it('B: 路径A correlation_update_u3 无 ON CONFLICT（DELETE + 多行 INSERT，据实恒过）', () => {
    // 队长任务书列路径A为疑似，实测该函数用 DELETE + 多行 VALUES INSERT，
    // 无 ON CONFLICT，且 related 已 HashSet 保序去重 —— 当前无缺陷。
    // 本断言编码 why：若将来在此引入 ON CONFLICT(doc_id, related_doc_id)
    // （相关列无唯一约束），同样会 42P10，故保留该不变量。
    const hasOnConflict = /ON\s+CONFLICT/.test(corrBody)
    const hasDelete = /DELETE\s+FROM\s+x_cms_correlation/.test(corrBody)
    const hasInsert = /INSERT\s+INTO\s+x_cms_correlation/.test(corrBody)
    const dedup = /HashSet::new\s*\(\)/.test(corrBody) && /\.retain\s*\(/.test(corrBody)
    expect(corrBody.length > 0 && !hasOnConflict && hasDelete && hasInsert && dedup).toBe(true)
  })

  it('C: 023 cipher.doc_id 无 UNIQUE 且 024 view_count.doc_id 有 UNIQUE（合法对照）', () => {
    // 说明缺陷根因与合法形态：同为 doc_id 作 ON CONFLICT 目标，
    // view_count 因 UNIQUE 合法、cipher 因无 UNIQUE 报 42P10。
    expect(cipherTable.length > 0).toBe(true)
    expect(/id\s+VARCHAR\(255\)\s+PRIMARY\s+KEY/.test(cipherTable)).toBe(true)
    expect(/doc_id\s+VARCHAR\(255\)\s+NOT\s+NULL(?!\s+UNIQUE)/.test(cipherTable)).toBe(true)
    expect(!/UNIQUE/i.test(cipherTable)).toBe(true)
    expect(viewTable.length > 0).toBe(true)
    expect(/doc_id\s+VARCHAR\(255\)\s+NOT\s+NULL\s+UNIQUE/.test(viewTable)).toBe(true)
  })

  it('CAS1: 权威参照逐字保留（无唯一约束禁用 ON CONFLICT 的注释与合法 PK 用法）', () => {
    expect(lib.includes('不能用 ON CONFLICT —— 先 UPDATE 后按需 INSERT。')).toBe(true)
    expect(lib.includes('UPSERT（修复旧代码对无唯一约束列使用 ON CONFLICT 的运行期错误）')).toBe(true)
    expect(lib.includes('ON CONFLICT (id) DO UPDATE SET data_value = $2')).toBe(true)
    expect(/ON CONFLICT \(doc_id\) DO UPDATE\s+SET view_count/.test(lib)).toBe(true)
  })

  it('CAS2: 发布加密两路由与管理门禁、upsert 调用点逐字保留', () => {
    expect(routes.includes('.route("/api/document/cipher/publish/content", put(document_cipher_publish_workflow_u3))')).toBe(true)
    expect(routes.includes('.route("/api/document/cipher/publish/content/mockputtopost", post(document_cipher_publish_workflow_mock_u3))')).toBe(true)
    const u3 = fnBody(lib, 'pub async fn document_cipher_publish_workflow_u3(')
    const mock = fnBody(lib, 'pub async fn document_cipher_publish_workflow_mock_u3(')
    expect(u3.includes('u2_require_admin(&pool, &session).await?;')).toBe(true)
    expect(mock.includes('u2_require_admin(&pool, &session).await?;')).toBe(true)
    expect(lib.includes('u3_cipher_upsert(pool, &ids, &cipher_text, &person_id).await?;')).toBe(true)
  })

  it('CAS3: 既往修复不回退（R233/R234/R237/R249）', () => {
    expect(att.includes('let filter_name = shared::db::escape_like(&filter_name);')).toBe(true)
    expect(att.includes('const MAX_BATCH_IDS: usize = 200;')).toBe(true)
    expect(att.includes('if ids.len() > MAX_BATCH_IDS {')).toBe(true)
    expect(lib.includes('let original_name = shared::db::escape_like(&original_name);')).toBe(true)
    expect(lib.includes('person_ids.retain(|pid| seen.insert(pid.clone()));')).toBe(true)
    expect(msg.includes('const MAX_BATCH_IDS: usize = 100;')).toBe(true)
    expect(msg.includes('if id_list.len() > MAX_BATCH_IDS {')).toBe(true)
  })

  it('CAS4: 测试自身无真值（口令/私钥/带密码连接串/真实域名）', () => {
    const selfText = read(SELF)
    const hasCred = /postgres:\/\/[^@\s]+:[^@\s]+@(?:[a-z0-9-]+\.)+[a-z]{2,}/i.test(selfText)
    const hasKey = /BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY/.test(selfText)
    const hasAssign = /\b(?:API_KEY|SECRET|PASSWORD|TOKEN)\s*=\s*["'][^"']{16,}["']/.test(selfText)
    expect(hasCred || hasKey || hasAssign).toBe(false)
  })
})
