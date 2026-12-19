// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 分享码落地入参纯函数解析。
 *
 * 可证伪点：分享码由 server domain/share.go:50-66 编码为
 * `base64url(payload).base64url(HMAC)` —— 恰好一段 '.'、两段非空、
 * 字符集 base64url。前端只做形状定性（验签是服务端权威），
 * 缺码/畸形码必须给出明确文案，不静默、不抛异常。
 */
import { describe, it, expect } from 'vitest'
import { parseShareLanding } from './shareLanding'

// 形状合法的样本（与 HMAC 内容无关，纯函数不验签）
const WELL_SHAPED = 'eyJsdXZlbF9pZCI6NywiVXNlcl9pZCI6MX0.QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVow'

describe('parseShareLanding 落地入参解析', () => {
  it('成功：H5 query 带形状合法的 share_code → ok + code 原样返回', () => {
    const r = parseShareLanding({ share_code: WELL_SHAPED })
    expect(r).toEqual({ ok: true, code: WELL_SHAPED })
  })

  it('缺码：空 query → 明确「无分享码」，不静默、不抛异常', () => {
    expect(parseShareLanding(undefined)).toEqual({
      ok: false, reason: 'missing', message: '无分享码',
    })
    expect(parseShareLanding({})).toEqual({
      ok: false, reason: 'missing', message: '无分享码',
    })
    expect(parseShareLanding({ share_code: '   ' })).toEqual({
      ok: false, reason: 'missing', message: '无分享码',
    })
  })

  it('畸形码：无点/多点/空段/非法字符 → 明确「无效分享码」', () => {
    for (const bad of ['not-a-code', 'a.b.c', '.sig', 'body.', 'has space.sig', 'body.*']) {
      expect(parseShareLanding({ share_code: bad })).toEqual({
        ok: false, reason: 'invalid', message: '无效分享码',
      })
    }
  })
})
