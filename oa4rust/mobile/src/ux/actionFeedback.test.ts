// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { clearActionThrottle, DEFAULT_THROTTLE_MS, feedback, onceAction } from './actionFeedback'

describe('移动端操作反馈', () => {
  it('有 uni 环境时用 showToast 给出成功 / 错误反馈', () => {
    const showToast = vi.fn()
    ;(globalThis as unknown as { uni?: unknown }).uni = { showToast }
    feedback.success('已保存')
    expect(showToast).toHaveBeenCalledWith({ title: '已保存', icon: 'success', duration: 1800 })
    feedback.error('保存失败')
    expect(showToast).toHaveBeenCalledWith({ title: '保存失败', icon: 'error', duration: 2500 })
    delete (globalThis as unknown as { uni?: unknown }).uni
  })

  it('无 uni 环境静默降级，不抛错', () => {
    delete (globalThis as unknown as { uni?: unknown }).uni
    expect(() => {
      feedback.success('x')
      feedback.error('y')
    }).not.toThrow()
  })
})

describe('onceAction 连点节流', () => {
  beforeEach(() => clearActionThrottle())

  it('窗口内重复触发被拦，窗口外放行', () => {
    expect(onceAction('submit', 1000)).toBe(true)
    expect(onceAction('submit', 1000 + DEFAULT_THROTTLE_MS - 1)).toBe(false)
    expect(onceAction('submit', 1000 + DEFAULT_THROTTLE_MS)).toBe(true)
  })

  it('不同 key 互不干扰', () => {
    expect(onceAction('a', 1000)).toBe(true)
    expect(onceAction('b', 1000)).toBe(true)
  })

  it('支持自定义窗口；clearActionThrottle 后可重新触发', () => {
    expect(onceAction('c', 100, 50)).toBe(true)
    expect(onceAction('c', 120, 50)).toBe(false)
    expect(onceAction('c', 200, 50)).toBe(true)
    expect(onceAction('c', 210, 50)).toBe(false)
    clearActionThrottle()
    expect(onceAction('c', 211, 50)).toBe(true)
  })
})
