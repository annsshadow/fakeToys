// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R680 / t196：person/{flag} 等管理类接口收敛后，/org/accounts 与 /org/directory 不在 /admin
 * 路由下，普通账号会收到 403。契约：
 *  - 403 必须与「真的没有数据」区分：页面不白屏，给出管理员权限提示与空态说明；
 *  - empower 列表必须带展示名 person_name，前端不得再把原始人员 id 渲染给用户；
 *  - 后端 empower 四类列表查询都补充 person_name。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { ADMIN_ONLY_HINT, isForbiddenError } from './adminAccess'

const here = dirname(fileURLToPath(import.meta.url))
const read = (name: string) => readFileSync(resolve(here, name), 'utf8')

describe('R680 t196 管理类页面的权限可见性', () => {
  it('403 与「无数据」可区分：403/Forbidden/ExceptionAccessDenied 判为无权限，401 不算', () => {
    expect(isForbiddenError({ status: 403 })).toBe(true)
    expect(isForbiddenError(new Error('Forbidden'))).toBe(true)
    expect(isForbiddenError(new Error('ExceptionAccessDenied'))).toBe(true)
    expect(isForbiddenError({ status: 401 })).toBe(false)
    expect(isForbiddenError(new Error('network down'))).toBe(false)
    expect(ADMIN_ONLY_HINT).toContain('管理员')
  })
  it('账号管理页：403 不白屏，保留页面骨架并给出管理员提示与空态说明', () => {
    const src = read('AccountManagementView.vue')
    expect(src).toContain("from './adminAccess'")
    expect(src).toContain('accountsForbidden')
    expect(src).toContain('data-testid="am-admin-required"')
    expect(src).toContain(':description="ADMIN_ONLY_HINT"')
  })
  it('通讯录页：403 同样给提示而不是假装空列表', () => {
    const src = read('OrgDirectoryView.vue')
    expect(src).toContain("from './adminAccess'")
    expect(src).toContain('directoryForbidden')
    expect(src).toContain('data-testid="od-admin-required"')
  })
  it('empower 列表：展示后端 person_name，不再把原始 id 渲染给用户', () => {
    const src = read('Personal.vue')
    expect(src).toContain('e.person_name')
    expect(src).not.toContain('e.toName || e.fromName || e.id')
  })
  it('后端 empower 四类列表查询都补充 person_name 展示名', () => {
    const src = readFileSync(resolve(here, '../../../../../backend/crates/empower/src/lib.rs'), 'utf8')
    expect(src).toContain('pub struct EmpowerInfoNamed')
    expect((src.match(/AS person_name/g) ?? []).length).toBe(4)
  })
})
