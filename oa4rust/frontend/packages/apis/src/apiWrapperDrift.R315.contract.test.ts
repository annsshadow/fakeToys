// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R315 F3 五处 API 封装方法/路径漂移真断言契约（vi.mock + toHaveBeenCalledWith，同 R313 范式）。
 * 后端真实注册（已逐处核对 .route 源码 + fixture，不臆造）：
 *   general_core_entity/lib.rs:1078 POST /general/dict/item/create（dictId 从 body 读）
 *   query_assemble_surface/lib.rs:617 POST /queryview/search（body.key）
 *   query_assemble_surface/lib.rs:404 POST /queryview/importmodel/list/{query}/{flag}
 *   program_center/routes.rs:632 POST /program/invoke/{flag}/execute
 *   jpush_core_entity/lib.rs:274 GET /jpush/core/entity/template/{id}（无 update 方法）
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

describe('R315 F3 五处封装方法/路径漂移', () => {
  beforeEach(() => vi.clearAllMocks())

  it('queryViewApi.importModelList 必须 POST /queryview/importmodel/list/{query}/{flag}', async () => {
    const { queryViewApi } = await import('./index.ts')
    await queryViewApi.importModelList('q1', 'f1')
    expect(mockPost).toHaveBeenCalledTimes(1)
    expect(mockPost).toHaveBeenCalledWith('/queryview/importmodel/list/q1/f1', {})
    expect(mockGet).not.toHaveBeenCalled()
  })

})
