// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t9 P0#3 组织导出/群组成员方法对齐契约。
 * 后端 organization_assemble_control 真实注册（逐条核对 axum .route 源码）：
 *   GET  /organization/assemble/control/export/export/all     lib.rs export_export_all
 *   PUT  /organization/assemble/control/group/{flag}/add/member     u2_router.rs group_add_member
 *   PUT  /organization/assemble/control/group/{flag}/delete/member  u2_router.rs group_delete_member
 * 前端曾用 POST（导出 POST、成员加/删 POST），与注册动词不一致会 405；
 * 本测试真断言动词+路径，改回 POST 即红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import type { Mock } from 'vitest'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mockGet: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })
const mockPost: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })
const mockPut: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })
const mockDelete: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })

vi.mock('@oa4rust/sdk', () => ({
  api: { get: mockGet, post: mockPost, put: mockPut, delete: mockDelete, upload: vi.fn() },
}))

describe('t9 P0#3 组织导出/群组成员：前端动词必须与后端注册一致', () => {
  beforeEach(() => vi.clearAllMocks())

  it('orgApi.exportAll 必须 GET /organization/assemble/control/export/export/all（非 POST）', async () => {
    const { orgApi } = await import('./index.ts')
    await orgApi.exportAll()
    expect(mockGet).toHaveBeenCalledTimes(1)
    expect(mockGet).toHaveBeenCalledWith('/organization/assemble/control/export/export/all')
    expect(mockPost).not.toHaveBeenCalled()
  })

  it('orgApi.groupAddMember 必须 PUT .../group/{flag}/add/member（非 POST）', async () => {
    const { orgApi } = await import('./index.ts')
    const payload = { person: ['p-1'] }
    await orgApi.groupAddMember('g-7', payload)
    expect(mockPut).toHaveBeenCalledTimes(1)
    expect(mockPut).toHaveBeenCalledWith('/organization/assemble/control/group/g-7/add/member', payload)
    expect(mockPost).not.toHaveBeenCalled()
  })

  it('orgApi.groupDeleteMember 必须 PUT .../group/{flag}/delete/member（非 POST）', async () => {
    const { orgApi } = await import('./index.ts')
    const payload = { person: ['p-1'] }
    await orgApi.groupDeleteMember('g-7', payload)
    expect(mockPut).toHaveBeenCalledTimes(1)
    expect(mockPut).toHaveBeenCalledWith('/organization/assemble/control/group/g-7/delete/member', payload)
    expect(mockPost).not.toHaveBeenCalled()
  })

  it('后端路由注册表 fixture 证明这三个动词（防前端再次漂移）', () => {
    const fixture = readFileSync(
      resolve(import.meta.dirname, '../../../../tests/contracts/backend-route-methods.fixture.ts'),
      'utf8',
    )
    expect(fixture).toContain("'/organization/assemble/control/export/export/all': ['GET']")
    expect(fixture).not.toMatch(/'\/organization\/assemble\/control\/export\/export\/all': \[[^\]]*'POST'/)
    expect(fixture).toMatch(/'\/organization\/assemble\/control\/group\/\{\}\/(add|delete)\/member': \[[^\]]*'PUT'/)
    expect(fixture).not.toMatch(/'\/organization\/assemble\/control\/group\/\{\}\/(add|delete)\/member': \[[^\]]*'POST'/)
  })
})
