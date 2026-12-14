// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { QueryClient } from '@tanstack/vue-query'
import { type WatchSource, watch } from 'vue'

/**
 * 查询缓存与登录人的隔离守卫。
 *
 * 视图 queryKey 普遍不含登录人（如 ['Collect', 'list']）：登录人变化
 * （登出 / 切换用户 / 换账号重登）时若保留查询缓存，staleTime 窗口内
 * 上一账号的数据会被直接渲染给当前账号——跨账号数据泄漏。
 * 登录人身份一旦变化即清空全部查询缓存。
 */
export function watchSessionCacheReset(
  queryClient: Pick<QueryClient, 'clear'>,
  currentUserUnique: WatchSource<string | null | undefined>,
): void {
  watch(currentUserUnique, (who, prev) => {
    if (who !== prev) {
      queryClient.clear()
      // C6：与 TanStack 查询缓存并列，一并清掉 Service Worker 的 CacheStorage。
      // SW 缓存键只是 URL、不含登录人；登出/换账号后旧缓存里可能还留着
      // 上一账号的响应（策略切换前的历史缓存），必须在这里一起清，避免串号。
      void clearOa4rustCaches()
    }
  })
}

/**
 * 删除本源下所有 `oa4rust-` 前缀的 CacheStorage 缓存（不动其他应用的缓存）。
 * 环境守卫：`caches` 在非安全上下文 / node 测试里不存在，此时静默跳过。
 */
export async function clearOa4rustCaches(): Promise<void> {
  if (typeof caches === 'undefined') return
  try {
    const keys = await caches.keys()
    await Promise.all(keys.filter((key) => key.startsWith('oa4rust-')).map((key) => caches.delete(key)))
  } catch {
    // CacheStorage 不可用（隐私模式/权限）不该影响登出流程
  }
}
