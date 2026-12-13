// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R484 通讯录新增人员入口契约：后端已有 person_create，前端必须提供可达入口且只走门面。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'

const dir = import.meta.dirname
const view = readFileSync(resolve(dir, 'OrgDirectoryView.vue'), 'utf8')
const facade = readFileSync(resolve(dir, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')

describe('R484 通讯录新增人员', () => {
  it('门面提供 createPerson 并命中已注册 POST 端点', () => {
    expect(typeof (orgPersonService as any).createPerson).toBe('function')
    expect(facade).toContain("api.post('/organization/assemble/control/person', body)")
  })

  it('视图有可达入口与表单，提交走门面并携带当前选中部门', () => {
    expect(view).toContain('data-testid="org-person-create-toggle"')
    expect(view).toContain('data-testid="org-person-create"')
    expect(view).toContain('orgPersonService.createPerson(')
    expect(view).toMatch(/unitId:\s*selectedUnitId\.value/)
    expect(view).not.toMatch(/api\.(get|post|put|delete)\(/)
  })
})
