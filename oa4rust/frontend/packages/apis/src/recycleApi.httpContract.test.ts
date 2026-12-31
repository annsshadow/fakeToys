// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * #632：公共 recycleApi 的删除/清空必须使用后端已注册 HTTP 方法与路径：
 * 单条永久删除 DELETE /recycle/{id}/delete，清空 DELETE /recycle/empty，
 * 列表 GET /recycle/list，恢复 POST /recycle/resume/{id}（ID 统一编码）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from '@oa4rust/sdk'
import { recycleApi } from './index'
import { recycleService } from './domainFacades'

let calls: Array<{ method: string; path: string; body?: unknown }>
let getSpy: ReturnType<typeof vi.spyOn>
let postSpy: ReturnType<typeof vi.spyOn>
let deleteSpy: ReturnType<typeof vi.spyOn>

beforeEach(() => {
  calls = []
  const ok = (method: string) => (path: string, body?: unknown) => {
    calls.push({ method, path, body })
    return Promise.resolve({ success: true, data: null })
  }
  getSpy = vi.spyOn(api, 'get').mockImplementation(ok('GET') as any)
  postSpy = vi.spyOn(api, 'post').mockImplementation(ok('POST') as any)
  deleteSpy = vi.spyOn(api, 'delete').mockImplementation(ok('DELETE') as any)
})
afterEach(() => {
  getSpy.mockRestore()
  postSpy.mockRestore()
  deleteSpy.mockRestore()
})

describe('#632 recycleApi HTTP 组合契约', () => {
  it('delete 命中 DELETE /recycle/{id}/delete 并编码 ID', async () => {
    await recycleApi.delete('sample')
    expect(calls).toEqual([{ method: 'DELETE', path: '/recycle/sample/delete', body: undefined }])
    calls = []
    await recycleApi.delete('a/b c')
    expect(calls).toEqual([{ method: 'DELETE', path: '/recycle/a%2Fb%20c/delete', body: undefined }])
  })

  it('empty 命中 DELETE /recycle/empty', async () => {
    await recycleApi.empty()
    expect(calls).toEqual([{ method: 'DELETE', path: '/recycle/empty', body: undefined }])
  })

  it('公共导出与桌面业务门面 recycleService 的 HTTP 组合一致', async () => {
    await recycleApi.delete('sample')
    await recycleService.permanentDelete('sample')
    await recycleApi.empty()
    await recycleService.empty()
    expect(calls).toEqual([
      { method: 'DELETE', path: '/recycle/sample/delete', body: undefined },
      { method: 'DELETE', path: '/recycle/sample/delete', body: undefined },
      { method: 'DELETE', path: '/recycle/empty', body: undefined },
      { method: 'DELETE', path: '/recycle/empty', body: undefined },
    ])
  })

  it('list 与 resume 仍命中真实读/恢复路由', async () => {
    await recycleApi.list()
    await recycleApi.resume('sample')
    expect(calls).toEqual([
      { method: 'GET', path: '/recycle/list', body: undefined },
      { method: 'POST', path: '/recycle/resume/sample', body: null },
    ])
  })
})
