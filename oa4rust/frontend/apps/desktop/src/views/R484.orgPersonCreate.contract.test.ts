// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R484 通讯录新增人员入口契约：后端已有 person_create，前端必须提供可达入口且只走门面。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'

const H = vi.hoisted(() => ({ calls: [] as Array<{ path: string; body: unknown }> }))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    post: async (path: string, body?: unknown) => {
      H.calls.push({ path, body })
      return { type: 'success', data: {} }
    },
    get: async () => ({ type: 'success', data: {} }),
    put: async () => ({ type: 'success', data: {} }),
    delete: async () => ({ type: 'success', data: {} }),
  },
}))

const dir = import.meta.dirname
const view = readFileSync(resolve(dir, 'OrgDirectoryView.vue'), 'utf8')
const facade = readFileSync(resolve(dir, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')

describe('R484 通讯录新增人员', () => {
  beforeEach(() => { H.calls = [] })

  it('门面提供 createPerson 并命中已注册 POST 端点', async () => {
    expect(typeof (orgPersonService as any).createPerson).toBe('function')
    // t798：改为真调用（不再匹配门面源码）。
    const body = { name: '新同事', unitId: 'd-1' }
    await orgPersonService.createPerson(body)
    expect(H.calls).toEqual([{ path: '/organization/assemble/control/person', body }])
  })

  // 保留：视图入口/表单/绑定需整页挂载 OrgDirectoryView（本轮未做 harness）。
  it('视图有可达入口与表单，提交走门面并携带当前选中部门', () => {
    expect(view).toContain('data-testid="org-person-create-toggle"')
    expect(view).toContain('data-testid="org-person-create"')
    expect(view).toContain('orgPersonService.createPerson(')
    expect(view).toMatch(/unitId:\s*selectedUnitId\.value/)
    expect(view).not.toMatch(/api\.(get|post|put|delete)\(/)
  })
})
