// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t399/R127：个人中心邮箱与通讯录联系方式/部门字段错配修复契约。
// 行为依据：auth_person.email 真列（001 DDL）；login 已取 email；
// whoami 查询遗漏 email 致 Personal.vue 读 user.email 恒空；
// u2_person.person_row_json 只投影 mobile/email/unitId（无 phone/unitName）。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const base = import.meta.dirname
const AUTH = resolve(base, '../../../../../backend/crates/auth/src/lib.rs')
const VUE = resolve(base, './OrgDirectoryApp.vue')
const DDL = resolve(base, '../../../../../backend/migrations/001_create_auth_tables.sql')
const U2 = resolve(base, '../../../../../backend/crates/organization_assemble_control/src/u2_person.rs')
const auth = readFileSync(AUTH, 'utf8')
const vue = readFileSync(VUE, 'utf8')
const ddl = readFileSync(DDL, 'utf8')
const u2 = readFileSync(U2, 'utf8')

// 反证开关：R127_STRICT=false 时仅保留结构锚点（三臂反证用），默认严格。
const STRICT = process.env.R127_STRICT !== 'false'

function whoamiSlice(): string {
  const start = auth.indexOf('pub async fn whoami(')
  if (start < 0) throw new Error('missing whoami handler')
  const end = auth.indexOf('pub async fn ', start + 1)
  return auth.slice(start, end < 0 ? auth.length : end)
}

describe('R127 个人中心邮箱与通讯录联系方式/部门真值契约', () => {
  it('①whoami 查询 SELECT 取 auth_person.email 真列', () => {
    const who = whoamiSlice()
    expect(who.length).toBeGreaterThan(0)
    if (STRICT) {
      expect(who).toContain('SELECT id, unique_id, name, mobile, email FROM auth_person')
      expect(who).toContain('row.get("email")')
    }
  })

  it('②whoami 响应保留 mail 空串并注入 email 真值（空值降级空串）', () => {
    const who = whoamiSlice()
    expect(who).toContain('map.insert("mail".to_string(), Value::String(String::new()))')
    if (STRICT) {
      expect(who).toContain('map.insert("email".to_string(), Value::String(email.unwrap_or_default()))')
    }
  })

  it('③通讯录联系方式优先显示 mobile（真投影无 phone）', () => {
    expect(vue).toContain('class="person-contact"')
    if (STRICT) {
      expect(vue).toContain("fmt(r.mobile ?? r.phone ?? r.email ?? '')")
      expect(vue).not.toContain("fmt(r.phone ?? r.email")
    }
  })

  it('④通讯录部门无名称时以 unitId 兜底', () => {
    expect(vue).toContain('class="person-dept"')
    if (STRICT) {
      expect(vue).toContain("fmt(r.unitName ?? r.unit ?? r.department ?? r.unitId ?? '')")
    }
  })

  it('⑤决策依据锁定：DDL email 真列 + u2_person 投影只返 mobile/email/unitId', () => {
    expect(ddl).toMatch(/email\s+VARCHAR\(255\)/)
    expect(u2).toContain('("mobile", "mobile")')
    expect(u2).toContain('("email", "email")')
    expect(u2).toContain('("unitId", "unit_id")')
    expect(u2).not.toContain('("phone",')
    expect(u2).not.toContain('("unitName",')
  })
})
