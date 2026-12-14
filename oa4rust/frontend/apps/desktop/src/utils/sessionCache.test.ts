// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it, vi } from 'vitest'
import { nextTick, ref } from 'vue'
import { watchSessionCacheReset, clearOa4rustCaches } from './sessionCache'

describe('watchSessionCacheReset', () => {
  it('登录人变化即清空查询缓存', async () => {
    const clear = vi.fn()
    const who = ref<string | null>('user-a')
    watchSessionCacheReset({ clear }, () => who.value)
    who.value = 'user-b'
    await nextTick()
    expect(clear).toHaveBeenCalledTimes(1)
  })

  it('登出（user → null）同样清缓存，重登（null → user）再清', async () => {
    const clear = vi.fn()
    const who = ref<string | null>('user-a')
    watchSessionCacheReset({ clear }, () => who.value)
    who.value = null
    await nextTick()
    expect(clear).toHaveBeenCalledTimes(1)
    who.value = 'user-b'
    await nextTick()
    expect(clear).toHaveBeenCalledTimes(2)
  })

  it('登录人未变（其他字段刷新）不触发清缓存', async () => {
    const clear = vi.fn()
    const who = ref<string | null>('user-a')
    watchSessionCacheReset({ clear }, () => who.value)
    who.value = 'user-a'
    await nextTick()
    expect(clear).not.toHaveBeenCalled()
  })
})

describe('clearOa4rustCaches（C6）', () => {
  it('登录人变化时 Only 清本源 oa4rust- 前缀缓存，不动其他应用缓存', async () => {
    const keys = vi.fn().mockResolvedValue(['oa4rust-v2', 'oa4rust-v1', 'other-app-cache'])
    const del = vi.fn().mockResolvedValue(true)
    vi.stubGlobal('caches', { keys, delete: del })

    await clearOa4rustCaches()

    expect(keys).toHaveBeenCalledTimes(1)
    expect(del).toHaveBeenCalledTimes(2)
    expect(del).toHaveBeenCalledWith('oa4rust-v2')
    expect(del).toHaveBeenCalledWith('oa4rust-v1')
    expect(del).not.toHaveBeenCalledWith('other-app-cache')
    vi.unstubAllGlobals()
  })

  it('caches 不存在（非安全上下文/node）时静默跳过，不抛错', async () => {
    vi.stubGlobal('caches', undefined)
    await expect(clearOa4rustCaches()).resolves.toBeUndefined()
    vi.unstubAllGlobals()
  })

  it('watchSessionCacheReset 换账号时同时清查询缓存与 CacheStorage', async () => {
    const del = vi.fn().mockResolvedValue(true)
    vi.stubGlobal('caches', { keys: vi.fn().mockResolvedValue(['oa4rust-v2']), delete: del })
    const clear = vi.fn()
    const who = ref<string | null>('user-a')
    watchSessionCacheReset({ clear }, () => who.value)
    who.value = 'user-b'
    await nextTick()
    await Promise.resolve() // 等 void clearOa4rustCaches() 的异步链
    expect(clear).toHaveBeenCalledTimes(1)
    expect(del).toHaveBeenCalledWith('oa4rust-v2')
    vi.unstubAllGlobals()
  })
})
