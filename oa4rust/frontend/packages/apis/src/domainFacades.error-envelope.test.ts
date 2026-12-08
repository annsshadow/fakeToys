// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * S0：门面统一 type=error 拦截。2xx + error 信封必须抛 ApiError（真实 message），
 * 不得被当成功数据渲染；成功信封原样透传（C1 双信封链不变）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'

class ApiError extends Error {
  constructor(public message: string, public status: number, public payload?: unknown) {
    super(message)
    this.name = 'ApiError'
  }
}

const mockState = { response: {} as Record<string, unknown> }

vi.mock('@oa4rust/sdk', () => ({
  ApiError,
  extractErrorMessage: (payload: unknown) => {
    const p = payload as { type?: unknown; message?: unknown; prompt?: unknown } | null
    if (!p || p.type !== 'error') return ''
    if (typeof p.message === 'string' && p.message.trim()) return p.message
    if (typeof p.prompt === 'string' && p.prompt.trim()) return p.prompt
    return ''
  },
  api: {
    get: () => Promise.resolve(mockState.response),
    post: () => Promise.resolve(mockState.response),
    put: () => Promise.resolve(mockState.response),
    delete: () => Promise.resolve(mockState.response),
    upload: () => Promise.resolve(mockState.response),
  },
  useSession: () => ({ state: { user: null } }),
}))

beforeEach(() => {
  mockState.response = {}
})

describe('门面 S0 type=error 拦截', () => {
  it('成功信封原样透传，保留 C1 双信封链', async () => {
    mockState.response = { success: true, data: { data: [{ id: 1 }] } }
    const { approvalTaskService: a } = await import('./domainFacades.ts')
    const res = await a.getTaskDetail('t1')
    expect((res as { data?: { data?: unknown[] } }).data?.data?.[0]).toEqual({ id: 1 })
  })

  it('type=error 信封抛 ApiError，携带后端真实 message', async () => {
    mockState.response = { type: 'error', message: 'task status is rejected，无法退回', prompt: 'ExceptionBadRequest' }
    const { approvalTaskService: a } = await import('./domainFacades.ts')
    let caught: unknown
    try {
      await a.rejectTask('t1', { opinion: 'x' })
    } catch (e) {
      caught = e
    }
    expect(caught).toBeInstanceOf(ApiError)
    expect((caught as ApiError).message).toBe('task status is rejected，无法退回')
    expect((caught as ApiError).payload).toMatchObject({ type: 'error' })
  })
})
