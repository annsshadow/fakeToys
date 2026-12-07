// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R249 A 类：cms 批量权限 personIds 无去重。u2_body_strs 只 filter_map、
// u2_write_permissions / u3_save_scope_permissions 逐条 INSERT 每 pid 一行，
// granted 按去重前条数累加；x_cms_permission 无 UNIQUE(scope, person_id) 兜底。
// personIds=["u1","u1"] → 2 行重复权限 + granted 虚高。
// 本测试编码 why：两条写权限路径必须在 for pid 循环前按 HashSet 保序去重；
// DELETE+事务+逐条 INSERT+granted 计数口径、权威参照与既往修复不得回退。
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const LIB = resolve(import.meta.dirname, '../src/lib.rs')
const ROUTES = resolve(import.meta.dirname, '../src/routes.rs')
const MIGRATION = resolve(import.meta.dirname, '../../../migrations/023_create_cms_assemble_tables.sql')
const ATT_LIB = resolve(import.meta.dirname, '../../attendance_assemble_control/src/lib.rs')
const MSG_LIB = resolve(import.meta.dirname, '../../message_assemble_communicate/src/lib.rs')
const SELF = resolve(import.meta.dirname, 'R249.permissionIdDedup.contract.test.ts')
const read = (p: string): string => readFileSync(p, 'utf8')
const lib = read(LIB)

// 从 fn 签名起切到下一个 fn / #[axum] 属性，保证断言只作用于目标函数体。
function fnBody(src: string, signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) return ''
  const tail = src.slice(start + signature.length)
  const nextFn = tail.search(/(?:pub\s+)?async\s+fn\s+|\bfn\s+|#\[axum::debug_handler\]/)
  return nextFn < 0 ? tail : tail.slice(0, nextFn)
}

// u2_write_permissions 体；category 走 u3_save_scope_permissions（含格式串 INSERT）。
const appFn = fnBody(lib, 'async fn u2_write_permissions(')
const catFn = fnBody(lib, 'async fn u3_save_scope_permissions(')
const personIdsLoopApp = appFn.indexOf('for pid in &person_ids')
const personIdsLoopCat = catFn.indexOf('for pid in &person_ids')

const hasDedup = (body: string, loopAt: number): boolean => {
  if (loopAt < 0) return false
  const before = body.slice(0, loopAt)
  return before.includes('HashSet::new()') && before.includes('retain(') && before.includes('seen.insert(')
}

describe('R249 批量权限 personIds 去重', () => {
  it('A: u2_write_permissions 的 for pid 前必须按 HashSet 保序去重（当前缺失→RED）', () => {
    expect(appFn).toContain('let person_ids = u2_body_strs(body, "personIds");')
    expect(personIdsLoopApp).toBeGreaterThan(0)
    expect(
      hasDedup(appFn, personIdsLoopApp),
      'u2_write_permissions 中 person_ids 取值后、for pid 前须有 HashSet::new()+retain+seen.insert 保序去重',
    ).toBe(true)
  })

  it('B: category 权限写路径 for pid 前必须按 HashSet 保序去重（当前缺失→RED）', () => {
    expect(catFn).toContain('INSERT INTO x_cms_permission (id, {}')
    expect(personIdsLoopCat).toBeGreaterThan(0)
    expect(
      hasDedup(catFn, personIdsLoopCat),
      'u3_save_scope_permissions 中 person_ids 取值后、for pid 前须有 HashSet 保序去重',
    ).toBe(true)
  })

  it('C: 权威参照逐字保留且 migration 无 UNIQUE(scope,person_id) 兜底', () => {
    expect(lib).toContain('批插前先去重（保序）')
    expect(lib).toContain('let created = related.len() as u64;')
    expect(lib).toContain('let mut seen = std::collections::HashSet::new();')
    expect(lib).toContain('related.retain(|t| seen.insert(t.clone()));')
    const migration = read(MIGRATION)
    const permTable = migration.slice(migration.indexOf('CREATE TABLE IF NOT EXISTS x_cms_permission'), migration.indexOf('CREATE TABLE IF NOT EXISTS x_cms_script'))
    expect(permTable).toContain('CREATE TABLE IF NOT EXISTS x_cms_permission')
    expect(permTable).toContain('person_id VARCHAR(255)')
    expect(/UNIQUE\s*\([^)]*person_id/i.test(permTable)).toBe(false)
  })

  it('CAS1: 两处权限写端点管理员门禁与路由注册保留', () => {
    const appGate = fnBody(lib, 'pub async fn permission_u2_app_info(')
    const catGate = fnBody(lib, 'pub async fn permission_u2_category_info(')
    expect(appGate).toContain('u2_require_admin(&pool, &session).await?;')
    expect(appGate).toContain('u2_write_permissions(&pool, "app_id", &id, &body).await')
    expect(catGate).toContain('u2_require_admin(&pool, &session).await?;')
    expect(catGate).toContain('u2_write_permissions(&pool, "category_id", &id, &body).await')
    const routes = read(ROUTES)
    expect(routes).toContain('.route("/api/appinfo/{id}/permission", post(permission_u2_app_info))')
    expect(routes).toContain('.route("/api/categoryinfo/{id}/permission", post(permission_u2_category_info))')
  })

  it('CAS2: DELETE 删旧 + 事务 + 逐条 INSERT + granted 累加口径保留', () => {
    expect(appFn).toContain('client.transaction().await?')
    expect(appFn).toContain('DELETE FROM x_cms_permission WHERE {} = $1 AND role_type = $2')
    expect(appFn).toContain('INSERT INTO x_cms_permission (id, role_type, permission_level, person_id)')
    expect(appFn).toContain('granted += tx')
    expect(appFn).toContain('tx.commit().await?')
    expect(catFn).toContain('client.transaction().await?')
    expect(catFn).toContain('DELETE FROM x_cms_permission WHERE {} = $1 AND role_type = $2 AND deleted_at IS NULL')
    expect(catFn).toContain('INSERT INTO x_cms_permission (id, {}, role_type, permission_level, person_id)')
    expect(catFn).toContain('granted += tx')
    expect(catFn).toContain('tx.commit().await?')
  })

  it('CAS3: R233/R234/R237 既往修复不回退', () => {
    const att = read(ATT_LIB)
    expect((att.match(/let filter_name = shared::db::escape_like\(&filter_name\);/g) ?? []).length).toBeGreaterThanOrEqual(2)
    expect(lib).toContain('let mut seen = std::collections::HashSet::new();')
    expect(lib).toContain('let original_name = shared::db::escape_like(&original_name);')
    const msg = read(MSG_LIB)
    expect(msg).toContain('const MAX_BATCH_IDS: usize = 100;')
    expect((msg.match(/if id_list\.len\(\) > MAX_BATCH_IDS \{/g) ?? []).length).toBeGreaterThanOrEqual(2)
  })

  it('CAS4: 测试自身不含密钥/口令/真实域名 IP/Bearer 头', () => {
    const forbidden = /(Bearer\s+[A-Za-z0-9._-]{8,}|postgres:\/\/[^\s'"]*:[^\s'"@]+@|BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY|https?:\/\/(?!localhost|127\.0\.0\.1)[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,})/
    const body = read(SELF).split('\n').filter((l) => !l.includes('forbidden')).join('\n')
    expect(forbidden.test(body)).toBe(false)
  })
})
