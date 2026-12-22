// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 分享邀请的纯函数（无 uni / 无网络依赖，可独立证伪）。
 *
 * 玩家端「生成分享码 → 把落地页链接发给好友」的链路：
 *  - 服务端 `GET /share/card/:levelID` 生成签名码（t386，committed）。
 *  - 好友打开落地页 `/subPackages/share/pages/share/share?share_code=<code>` 解析并跳关（t387）。
 *
 * 这里只做两件确定性事情：
 *  1. 从服务端返回形状里取出分享码（缺失/畸形即拒绝，不静默发坏链接）。
 *  2. 拼出落地页路径（唯一拼接点，避免各页面各写一份导致参数漂移）。
 *
 * 合规：本函数不拼任何微信 SDK / 卡片参数 / 邀请奖励文案，只产出站内路径。
 */

/** 与落地页 parseShareLanding 共用的形状口径：base64url(body).base64url(sig)。 */
const SHARE_CODE_SHAPE = /^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/

/** 分享码落地页路径（H5 / 小程序 route 通用，带 query）。 */
export const SHARE_LANDING_PATH = '/subPackages/share/pages/share/share'

/**
 * 从服务端分享卡片响应里取合法分享码。
 *
 * - 响应为空 / code 非字符串 / 形状不符 → null（调用方据此给可读提示，不发坏链接）。
 * - 形状合法 → 原样返回（真实验签仍由服务端 POST /share/resolve 权威判定）。
 */
export function extractShareCode(card: unknown): string | null {
  const raw = (card as { code?: unknown } | null)?.code
  if (typeof raw !== 'string') return null
  const code = raw.trim()
  return SHARE_CODE_SHAPE.test(code) ? code : null
}

/**
 * 拼出可复制给好友的落地页路径。
 *
 * 用 encodeURIComponent 保护分享码里的 '.'/'-'/'_' 之外的任何字符；
 * 形状已由 extractShareCode 校验，这里不会再引入歧义。
 */
export function buildShareInviteUrl(code: string): string {
  return `${SHARE_LANDING_PATH}?share_code=${encodeURIComponent(code)}`
}
