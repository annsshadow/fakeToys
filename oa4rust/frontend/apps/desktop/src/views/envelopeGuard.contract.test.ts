// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { describeFailure, requireSuccess } from './envelopeGuard'

describe('requireSuccess（拦截 2xx + type=error 信封）', () => {
  it('成功响应原样返回', () => {
    const resp = { type: 'success', data: { id: 1 } }
    expect(requireSuccess(resp)).toBe(resp)
  })

  it('type=error 信封抛出 name=ApiError 的错误，message 取后端真实 message', () => {
    const resp = { type: 'error', message: '目标不存在' }
    try {
      requireSuccess(resp)
      throw new Error('应当抛出')
    } catch (err) {
      const e = err as Error & { name: string; payload?: unknown }
      expect(e.name).toBe('ApiError')
      expect(e.message).toBe('目标不存在')
      expect(e.payload).toBe(resp)
    }
  })

  it('无 message 时取 prompt', () => {
    expect(() => requireSuccess({ type: 'error', prompt: '请重试' })).toThrow('请重试')
  })

  it('message/prompt 都无时回退「请求失败」', () => {
    expect(() => requireSuccess({ type: 'error' })).toThrow('请求失败')
  })

  it('非对象或 type 非 error 一律放行', () => {
    expect(requireSuccess(null)).toBe(null)
    expect(requireSuccess(undefined)).toBe(undefined)
    expect(requireSuccess('ok')).toBe('ok')
    expect(requireSuccess({ type: 'success' })).toEqual({ type: 'success' })
    expect(requireSuccess({ type: 123 })).toEqual({ type: 123 })
  })
})

describe('describeFailure', () => {
  it('带 message 的 Error → 标签 + 真实消息', () => {
    expect(describeFailure('保存', new Error('网络异常'))).toBe('保存：网络异常')
  })

  it('无 message 的 Error / 非 Error → 服务端未确认', () => {
    expect(describeFailure('保存', new Error(''))).toBe('保存：服务端未确认')
    expect(describeFailure('保存', 'boom')).toBe('保存：服务端未确认')
    expect(describeFailure('保存', undefined)).toBe('保存：服务端未确认')
  })
})
