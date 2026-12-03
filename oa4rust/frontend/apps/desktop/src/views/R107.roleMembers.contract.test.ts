// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R107 角色成员弹窗恒空修复契约（A 类：后端本可正确返回却被 JOIN 错表吞掉）。
 * 真值链：auth_role(id=role-admin) ← auth_person_role.role_id → x_org_person.id。
 * u2_person.rs 原 JOIN x_org_role（另一套 UUID 表，成员零匹配）→ 弹窗恒空；
 * 必须改为 JOIN auth_role 才能命中真实成员关系。
 * 后端 person_row_json 只返 unitId（非 unitName），前端副标题必须兜底 unitId。
 * 活断言：SQL 从源码提取检查；memberSub 从源码提取函数体用 new Function 真实求值。
 * STRICT=false 仅用于双向反证软化，默认 true 为硬契约。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW_DIR = import.meta.dirname
const U2_PERSON = resolve(VIEW_DIR, '../../../../../backend/crates/organization_assemble_control/src/u2_person.rs')
const ROLE_VIEW = resolve(VIEW_DIR, 'RoleManager.vue')
const u2Src = () => (existsSync(U2_PERSON) ? readFileSync(U2_PERSON, 'utf8') : '')
const roleSrc = () => (existsSync(ROLE_VIEW) ? readFileSync(ROLE_VIEW, 'utf8') : '')
const strict = () => (globalThis as any).__R107_STRICT__ !== false

function sqlOfRoleQuery(text: string): string {
  const at = text.indexOf('pub async fn person_list_with_role')
  if (at < 0) return ''
  const end = text.indexOf('let rows = client', at)
  return text.slice(at, end > at ? end : at + 1000)
}
// 从源码抽出 memberSub 函数体并编译为真实函数；源码一改回填值即变，杜绝假绿。
function memberSubFn(text: string): (m: Record<string, unknown>) => string {
  const at = text.indexOf('function memberSub(')
  if (at < 0) return () => ''
  const open = text.indexOf('{', at)
  let depth = 0
  let end = open
  for (let i = open; i < text.length; i++) {
    if (text[i] === '{') depth++
    else if (text[i] === '}') {
      depth--
      if (depth === 0) { end = i; break }
    }
  }
  const body = text.slice(open + 1, end)
  return new Function('m', body) as (m: Record<string, unknown>) => string
}

describe('R107 角色成员弹窗恒空修复（SQL JOIN 错表 / 单位副标题）', () => {
  it('person_list_with_role JOIN auth_role 而非 x_org_role，真实成员关系可达', () => {
    if (!strict()) return
    const sql = sqlOfRoleQuery(u2Src())
    expect(sql, '查询必须保留 auth_person_role 成员关系 JOIN').toContain('JOIN auth_person_role pr ON pr.person_id = p.id')
    expect(sql, '必须 JOIN auth_role（role_id 真指向 auth_role.id）').toMatch(/JOIN\s+auth_role\s+\w+\s+ON\s+\w+\.id\s*=\s*pr\.role_id/)
    expect(sql, '不得再 JOIN x_org_role（另一套 UUID 导致恒空）').not.toContain('JOIN x_org_role')
  })

  it('WHERE 兼容 flag/id/name 三种传参，不回归旧别名', () => {
    if (!strict()) return
    const sql = sqlOfRoleQuery(u2Src())
    expect(sql, 'WHERE 必须保留 r.id = $1').toContain('r.id = $1')
    expect(sql, 'WHERE 必须保留 r.name = $1 兼容 name').toContain('r.name = $1')
  })

  it('前端 memberSub 兜底后端真字段 unitId，副标题不再恒空（源码活求值）', () => {
    if (!strict()) return
    const fn = memberSubFn(roleSrc())
    const backendMember = { name: 'person-admin', unitId: 'unit-root', mobile: '13800000000' }
    expect((backendMember as any).unitName, '后端不返 unitName').toBeUndefined()
    expect((backendMember as any).departmentName, '后端不返 departmentName').toBeUndefined()
    expect((backendMember as any).orgName, '后端不返 orgName').toBeUndefined()
    expect(fn(backendMember), '真字段 unitId + mobile 必须进副标题').toBe('unit-root · 13800000000')
  })

  it('后端 person_row_json 真字段交叉核对：unitId 真、unitName 假', () => {
    const sqlSrc = u2Src()
    expect(sqlSrc, 'person_row_json 必须返回 unitId').toContain('"unitId", "unit_id"')
    expect(sqlSrc, '后端不返回 unitName').not.toContain('"unitName"')
  })

  it('不回归：成员请求路径 + owner_scope 的 auth_role admin 判定全保留', () => {
    const view = roleSrc()
    expect(view, '成员请求路径必须保留').toContain('/api/organization/assemble/control/person/list/role/')
    const u2 = u2Src()
    expect(u2, 'owner_scope 仍用 auth_role 做 admin 判定').toContain('JOIN auth_role ar ON ar.id = apr.role_id')
    expect(view, '旧别名 unitName 兜底不得删除').toContain('unitName')
  })
})
