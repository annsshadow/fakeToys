// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { ApiError, PermissionError } from '@oa4rust/sdk'
import { describe, expect, it } from 'vitest'
import {
  collectMutationErrorMessage,
  COLLECT_FORBIDDEN_MESSAGE,
  COLLECT_GENERIC_ERROR_MESSAGE,
} from './collectError'

describe('collectMutationErrorMessage（403 与其它失败分开提示）', () => {
  it('PermissionError → 明确的无权限文案', () => {
    expect(collectMutationErrorMessage(new PermissionError('forbidden'))).toBe(COLLECT_FORBIDDEN_MESSAGE)
  })

  it('其它 ApiError → 通用失败文案', () => {
    expect(collectMutationErrorMessage(new ApiError('HTTP 500', 500))).toBe(COLLECT_GENERIC_ERROR_MESSAGE)
  })

  it('普通 Error / 非 Error 值 → 通用失败文案', () => {
    expect(collectMutationErrorMessage(new Error('network'))).toBe(COLLECT_GENERIC_ERROR_MESSAGE)
    expect(collectMutationErrorMessage('boom')).toBe(COLLECT_GENERIC_ERROR_MESSAGE)
    expect(collectMutationErrorMessage(undefined)).toBe(COLLECT_GENERIC_ERROR_MESSAGE)
  })
})
