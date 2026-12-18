// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * apis/index.ts 尾段转发器形状测试（覆盖补盲）。
 *
 * index.ts 里 API 模块的绝大多数一行转发器已由
 * api-coverage-generated.test.ts 实跑覆盖；本文件钉死仍无覆盖的
 * 3 个单方法模块（editor/uuid/appConfig）——断言每个方法转发到正确的
 * 动词 + 路径，防止生成器/手工编辑改坏端点。
 *
 * 2026-12-18（t384）：exportDetailApi / importDetailApi / processplatformSurfaceApi
 * 经复核为 0 调用的死包装，已从 index.ts 删除，对应断言同步移除。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mockCalls: Array<{ verb: 'get' | 'post' | 'put' | 'delete'; path: string; body?: unknown }> = []

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      mockCalls.push({ verb: 'get', path })
      return Promise.resolve({ success: true, data: {} })
    },
    post: (path: string, body?: unknown) => {
      mockCalls.push({ verb: 'post', path, body })
      return Promise.resolve({ success: true, data: undefined })
    },
    put: (path: string, body?: unknown) => {
      mockCalls.push({ verb: 'put', path, body })
      return Promise.resolve({ success: true, data: undefined })
    },
    delete: (path: string) => {
      mockCalls.push({ verb: 'delete', path })
      return Promise.resolve({ success: true, data: undefined })
    },
    upload: (path: string) => {
      mockCalls.push({ verb: 'post', path })
      return Promise.resolve({ success: true, data: {} })
    },
  },
}))

beforeEach(() => {
  mockCalls.length = 0
})

describe('uncovered single-method module forwarders', () => {
  it('pins verb + path for editor / uuid / appConfig', async () => {
    const m = await import('./index.ts')
    await m.editorApi.list()
    await m.uuidApi.random()
    await m.appConfigApi.get('app-1')
    expect(mockCalls).toEqual([
      { verb: 'get', path: '/editor/list' },
      { verb: 'get', path: '/uuid/random' },
      { verb: 'get', path: '/appconfig/app-1' },
    ])
  })
})
