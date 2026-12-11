// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { getOAApp, getOARouter } from './app'

describe('app accessors before createOAApp()', () => {
  it('getOAApp throws a clear error when the app has not been created yet', () => {
    expect(() => getOAApp()).toThrow('createOAApp() not called yet')
  })

  it('getOARouter throws a clear error when the app has not been created yet', () => {
    expect(() => getOARouter()).toThrow('createOAApp() not called yet')
  })
})
