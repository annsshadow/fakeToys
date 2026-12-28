// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 子路径部署下的 API 基址契约（t24）
 *
 * nginx 把 /augmentor-api/ 剥离前缀反代到后端，前端必须用同源相对基址；
 * 一旦烘入绝对域名或未替换占位符，浏览器会在 fetch 阶段直接失败。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => {
  const instance = {
    get: vi.fn(),
    post: vi.fn(),
    put: vi.fn(),
    delete: vi.fn(),
    interceptors: {
      request: { use: vi.fn() },
      response: { use: vi.fn() },
    },
  }
  return { instance, create: vi.fn(() => instance) }
})

vi.mock('axios', () => ({
  default: { create: mocks.create },
}))

afterEach(() => {
  vi.unstubAllEnvs()
  vi.resetModules()
  mocks.create.mockClear()
})

describe('API 基址推导', () => {
  it('子路径 VITE_BASE=/augmentor/ 默认推导同源 /augmentor-api/api', async () => {
    vi.stubEnv('VITE_BASE', '/augmentor/')
    vi.stubEnv('VITE_API_BASE', '')
    vi.resetModules()
    await import('./api')
    expect(mocks.create).toHaveBeenCalledWith({ baseURL: '/augmentor-api/api', timeout: 30000 })
  })

  it('显式 VITE_API_BASE 仍覆盖推导值', async () => {
    vi.stubEnv('VITE_BASE', '/augmentor/')
    vi.stubEnv('VITE_API_BASE', '/augmentor-api/api')
    vi.resetModules()
    await import('./api')
    expect(mocks.create).toHaveBeenCalledWith({ baseURL: '/augmentor-api/api', timeout: 30000 })
  })
})
