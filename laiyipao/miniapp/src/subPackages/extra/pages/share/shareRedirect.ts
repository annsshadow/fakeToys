// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 旧分享链接（`/subPackages/extra/pages/share/share`）兼容壳的纯函数（t888）。
 *
 * t881 把落地页迁进独立分包 `/subPackages/share` 后，旧地址不再注册；
 * 但已发出的分享卡片有 30 天 TTL，期内仍可能被打开，直接 404 是不可接受的。
 *
 * 这里只做一件事：把旧页面 onLoad 拿到的 query **原样**拼回新落地页路径。
 * 不解析分享码、不登录、不请求 —— 解析逻辑仍只有新页面一份。
 */
import { SHARE_LANDING_PATH } from '@/components/share/shareInvite'

/**
 * 旧路径 → 新落地页的重定向 URL。
 *
 * - 保留 query 的全部键值与原顺序（未知参数也不丢，未来加参数无需改这里）。
 * - 值来自 uni 的 onLoad（已解码），因此逐项 encodeURIComponent 重新编码。
 * - 数组值（同名参数重复出现）逐项展开，避免被静默合并成一个。
 * - 无 query 时返回裸路径，不拼多余的 `?`。
 */
export function buildShareLegacyRedirect(
  query?: Record<string, string | string[] | undefined> | null,
): string {
  const pairs: string[] = []
  for (const [key, value] of Object.entries(query ?? {})) {
    if (value === undefined) continue
    for (const item of Array.isArray(value) ? value : [value]) {
      pairs.push(`${encodeURIComponent(key)}=${encodeURIComponent(item)}`)
    }
  }
  return pairs.length > 0 ? `${SHARE_LANDING_PATH}?${pairs.join('&')}` : SHARE_LANDING_PATH
}
