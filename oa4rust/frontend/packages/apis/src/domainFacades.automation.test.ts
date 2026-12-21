// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * approvalTaskService 的自动化规则门面（t1000）。
 *
 * 断言四个方法的 URL / HTTP 方法 / 参数序列化 / 响应解包，以及 400 原文透传。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown; params?: unknown }>,
  listResponse: {
    type: 'success',
    data: {
      enabled: true,
      rules: [
        {
          id: 1,
          name: 'r1',
          enabled: true,
          event: 'task_completed',
          action: 'message',
          action_config: { title: 't' },
        },
      ],
    },
  } as Record<string, unknown>,
}))

vi.mock('@oa4rust/sdk', () => {
  class ApiError extends Error {
    constructor(
      message: string,
      readonly status: number,
      readonly payload?: unknown,
    ) {
      super(message)
      this.name = 'ApiError'
    }
  }
  const extractErrorMessage = (resp: unknown) =>
    String((resp as { message?: unknown } | null)?.message ?? '')
  return {
    ApiError,
    extractErrorMessage,
    api: {
      get: async (path: string, opts?: { params?: unknown }) => {
        H.calls.push({ verb: 'get', path, params: opts?.params })
        return H.listResponse
      },
      post: async (path: string, body?: unknown) => {
        H.calls.push({ verb: 'post', path, body })
        if (path.endsWith('/automation/enabled'))
          return { type: 'success', data: { enabled: (body as { enabled?: boolean })?.enabled } }
        return { type: 'success', data: { id: 2 } }
      },
      put: async (path: string, body?: unknown) => {
        H.calls.push({ verb: 'put', path, body })
        return { type: 'success', data: { id: 2, enabled: false } }
      },
      delete: async (path: string) => {
        H.calls.push({ verb: 'delete', path })
        return { type: 'success', data: { id: 2 } }
      },
    },
  }
})

import { approvalTaskService } from './domainFacades'

const BASE = '/processplatform/service/processing/automation/rule'
// list 的 GET 注册在后端复数路径 /automation/rules（routes.rs:67、fixture backend-route-methods L2459）；
// create/update/delete 仍走单数 BASE，勿把两者统一。
const LIST_BASE = `${BASE}s`

describe('approvalTaskService 自动化规则门面（t1000）', () => {
  beforeEach(() => {
    H.calls = []
    H.listResponse = { type: 'success', data: { enabled: true, rules: [] } }
  })

  it('listAutomationRules：GET + query 参数序列化 + 响应解包', async () => {
    H.listResponse = {
      type: 'success',
      data: { enabled: true, rules: [{ id: 1, name: 'r1', enabled: true, event: 'task_completed', action: 'message', action_config: {} }] },
    }
    const res = (await approvalTaskService.listAutomationRules({
      enabled: true,
      limit: 10,
      offset: 20,
    })) as unknown as { data: { enabled: boolean; rules: Array<{ name: string }> } }
    expect(H.calls).toEqual([
      { verb: 'get', path: LIST_BASE, params: { enabled: 'true', limit: '10', offset: '20' } },
    ])
    expect(res.data.enabled).toBe(true)
    expect(res.data.rules[0].name).toBe('r1')
  })

  it('listAutomationRules：不传参数时不带 query', async () => {
    await approvalTaskService.listAutomationRules()
    expect(H.calls).toEqual([{ verb: 'get', path: LIST_BASE, params: {} }])
  })

  it('createAutomationRule：POST + body 原样', async () => {
    const body = {
      name: 'r2',
      event_type: 'task_completed',
      action_type: 'message' as const,
      action_config: { title: 't', body: 'b' },
    }
    await approvalTaskService.createAutomationRule(body)
    expect(H.calls).toEqual([{ verb: 'post', path: BASE, body }])
  })

  it('updateAutomationRule：PUT + id 拼接 + body', async () => {
    await approvalTaskService.updateAutomationRule(7, { enabled: false })
    expect(H.calls).toEqual([{ verb: 'put', path: `${BASE}/7`, body: { enabled: false } }])
  })

  it('deleteAutomationRule：DELETE + id 拼接', async () => {
    await approvalTaskService.deleteAutomationRule(42)
    expect(H.calls).toEqual([{ verb: 'delete', path: `${BASE}/42` }])
  })

  it('错误透传：400 的服务端原文不丢', async () => {
    H.listResponse = { type: 'error', message: 'name: 已存在' }
    await expect(approvalTaskService.listAutomationRules()).rejects.toThrow('name: 已存在')
  })

  it('setAutomationEnabled：POST 开关路径 + body + 响应解包（t21）', async () => {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const res = (await (approvalTaskService as any).setAutomationEnabled(false)) as { data: { enabled: boolean } }
    expect(H.calls).toEqual([
      { verb: 'post', path: '/processplatform/service/processing/automation/enabled', body: { enabled: false } },
    ])
    expect(res.data.enabled).toBe(false)
  })

})
