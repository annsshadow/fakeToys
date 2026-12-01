// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it, vi } from 'vitest'
import { describeActionError, useAsyncAction } from './useAsyncAction'

describe('useAsyncAction：异步操作流畅性', () => {
  it('pending 期间重复 run 复用在途 Promise，只发一次请求', async () => {
    let resolve!: (v: string) => void
    const action = vi.fn(
      () =>
        new Promise<string>((r) => {
          resolve = r
        }),
    )
    const a = useAsyncAction(action)
    const p1 = a.run()
    const p2 = a.run()
    expect(p1).toBe(p2)
    expect(a.pending.value).toBe(true)
    expect(action).toHaveBeenCalledTimes(1)
    resolve('ok')
    expect(await p1).toBe('ok')
    expect(a.status.value).toBe('success')
    expect(a.pending.value).toBe(false)
  })

  it('失败写入 error/status 且返回 undefined，不向调用方抛错', async () => {
    const onError = vi.fn()
    const a = useAsyncAction(
      async () => {
        throw new Error('   ')
      },
      { errorLabel: '保存', onError },
    )
    expect(await a.run()).toBeUndefined()
    expect(a.status.value).toBe('error')
    expect(a.error.value).toBe('保存：未知错误')
    expect(onError).toHaveBeenCalledWith('保存：未知错误')
  })

  it('成功消息支持函数与自定义回调', async () => {
    const onSuccess = vi.fn()
    const a = useAsyncAction(async () => 42, {
      successMessage: (r) => `创建成功：${r}`,
      onSuccess,
    })
    expect(await a.run()).toBe(42)
    expect(onSuccess).toHaveBeenCalledWith('创建成功：42')
  })

  it('reset 清空状态，且可再次执行', async () => {
    const a = useAsyncAction(async () => 'x')
    await a.run()
    a.reset()
    expect(a.status.value).toBe('idle')
    expect(a.error.value).toBe('')
    expect(await a.run()).toBe('x')
  })

  it('describeActionError 处理 Error / 非 Error / 空消息', () => {
    expect(describeActionError('删除', new Error('超时'))).toBe('删除：超时')
    expect(describeActionError('删除', 'boom')).toBe('删除：未知错误')
    expect(describeActionError('删除', new Error('  '))).toBe('删除：未知错误')
  })
})
