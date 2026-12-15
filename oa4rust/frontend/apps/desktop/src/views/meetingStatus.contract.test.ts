// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { meetingCompletedFromResponse, meetingStatusClass, meetingStatusText } from './meetingStatus'

describe('meetingStatusText / meetingStatusClass（多值域兼容）', () => {
  it('英文 active 值域 → 进行中', () => {
    for (const status of ['1', 'processing', 'accepted', 'confirmed']) {
      expect(meetingStatusText(status)).toBe('进行中')
      expect(meetingStatusClass(status)).toBe('active')
    }
  })

  it('英文 ended 值域 → 已结束', () => {
    for (const status of ['2', 'completed', 'denied', 'rejected']) {
      expect(meetingStatusText(status)).toBe('已结束')
      expect(meetingStatusClass(status)).toBe('ended')
    }
  })

  it('未知/缺省状态 → 未开始（不误显示进行中）', () => {
    for (const status of [undefined, '', 'wait', 'unknown']) {
      expect(meetingStatusText(status)).toBe('未开始')
      expect(meetingStatusClass(status)).toBe('pending')
    }
  })
})

describe('meetingCompletedFromResponse（消费权威布尔值）', () => {
  it('data.completed 严格为 true 才返回 true', () => {
    expect(meetingCompletedFromResponse({ data: { completed: true } })).toBe(true)
  })

  it('completed 非 true 一律 false', () => {
    expect(meetingCompletedFromResponse({ data: { completed: false } })).toBe(false)
    expect(meetingCompletedFromResponse({ data: { completed: 'true' } })).toBe(false)
    expect(meetingCompletedFromResponse({ data: { completed: 1 } })).toBe(false)
    expect(meetingCompletedFromResponse({ data: {} })).toBe(false)
  })

  it('非对象响应或 data 非对象一律 false', () => {
    expect(meetingCompletedFromResponse(undefined)).toBe(false)
    expect(meetingCompletedFromResponse(null)).toBe(false)
    expect(meetingCompletedFromResponse('done')).toBe(false)
    expect(meetingCompletedFromResponse({})).toBe(false)
    expect(meetingCompletedFromResponse({ data: null })).toBe(false)
    expect(meetingCompletedFromResponse({ data: 'ok' })).toBe(false)
  })
})
