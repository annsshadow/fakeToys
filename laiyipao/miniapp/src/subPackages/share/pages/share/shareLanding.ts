// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 分享落地入参的纯函数解析（无 uni / 无网络依赖，可独立证伪）。
 *
 * 分享码由 server `domain/share.go:50-66` 编码为
 * `base64url(payload).base64url(HMAC-SHA256)`：恰好一段 '.'、两段非空、
 * 字符集 base64url。前端只做**形状定性**（真实验签是服务端权威），
 * 缺码 / 畸形码必须返回明确文案，不静默跳首页、不抛未捕获异常。
 *
 * 与服务端 `splitShareCode`（domain/share.go:103-113）保持同一形状口径，
 * 前端提前拦住畸形码只是为了给出可读提示、省一次注定 400 的请求。
 */

export type ShareLandingParse =
  | { ok: true; code: string }
  | { ok: false; reason: 'missing' | 'invalid'; message: string }

/** base64url(body).base64url(sig)，恰好一个 '.'，两段非空且只含 base64url 字符。 */
const SHARE_CODE_SHAPE = /^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/

/**
 * 解析 H5 query（onLoad 的 options.query）里的 share_code。
 *
 * - 缺码（query 为空 / 字段缺失 / 纯空白）→ reason='missing'，文案「无分享码」
 * - 畸形码（形状不符）→ reason='invalid'，文案「无效分享码」
 * - 形状合法 → ok=true，原样返回 code（是否签名有效交给 POST /share/resolve）
 */
export function parseShareLanding(
  query: Record<string, unknown> | null | undefined,
): ShareLandingParse {
  const raw = query?.share_code
  if (typeof raw !== 'string' || raw.trim() === '') {
    return { ok: false, reason: 'missing', message: '无分享码' }
  }
  const code = raw.trim()
  if (!SHARE_CODE_SHAPE.test(code)) {
    return { ok: false, reason: 'invalid', message: '无效分享码' }
  }
  return { ok: true, code }
}
