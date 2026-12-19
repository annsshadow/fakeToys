// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * 玩家端分享邀请纯函数判据。
 *
 * 可证伪：文件不存在 → import 即红；实现后逐条必绿。
 * 覆盖：合法码透传 / 形状非法拒绝 / 空响应拒绝 / URL 拼接与转义。
 */
import { describe, it, expect } from 'vitest'
import { extractShareCode, buildShareInviteUrl, SHARE_LANDING_PATH } from './shareInvite'

const WELL_SHAPED = 'eyJsdXZlbF9pZCI6NywiVXNlcl9pZCI6MX0.QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVow'

describe('pages/share/shareInvite 玩家端邀请纯函数', () => {
  it('合法形状的分享码从卡片响应里取出', () => {
    expect(extractShareCode({ code: WELL_SHAPED, level_id: 7 })).toBe(WELL_SHAPED)
  })

  it('畸形码（无分隔符 / 两段空 / 含空格）一律拒绝，不发坏链接', () => {
    for (const bad of ['notdot', 'a.', '.b', `${WELL_SHAPED} x`, 'a.b.c']) {
      expect(extractShareCode({ code: bad })).toBeNull()
    }
  })

  it('空响应 / 非字符串 code / null 拒绝（服务端失败时静默不发）', () => {
    expect(extractShareCode(null)).toBeNull()
    expect(extractShareCode(undefined)).toBeNull()
    expect(extractShareCode({})).toBeNull()
    expect(extractShareCode({ code: 123 })).toBeNull()
  })

  it('落地页 URL 唯一拼接点：路径 + share_code query', () => {
    expect(buildShareInviteUrl(WELL_SHAPED)).toBe(
      `${SHARE_LANDING_PATH}?share_code=${WELL_SHAPED}`,
    )
  })
})
