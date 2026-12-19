// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t394 玩家端分享入口闭环契约（源码扫描，可证伪）。
 *
 * 旧代码：结算页无分享入口 / client 无生成端封装 → 逐条红。
 * 修复后：端到端链路每一环都有实证锚点 → 全绿。
 *
 * 覆盖：结算页挂载组件 + 成功结算才显示 + 端点封装存在 + 组件生成并复制落地页链接。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath, URL } from 'node:url'

const BATTLE = fileURLToPath(new URL('../../pages/battle/battle.vue', import.meta.url))
const CLIENT = fileURLToPath(new URL('../../api/client.ts', import.meta.url))
const CARD = fileURLToPath(new URL('./ShareChallengeCard.vue', import.meta.url))
const battle = readFileSync(BATTLE, 'utf8')
const client = readFileSync(CLIENT, 'utf8')
const card = readFileSync(CARD, 'utf8')

describe('t394 玩家端分享入口闭环契约', () => {
  it('结算页挂载 ShareChallengeCard 并传 levelId', () => {
    expect(battle).toContain('<ShareChallengeCard')
    expect(battle).toMatch(/<ShareChallengeCard[^>]*v-if="!settleFailed"/)
    expect(battle).toMatch(/<ShareChallengeCard[^>]*:level-id="levelId"/)
  })

  it('客户端封装生成端点 GET /share/card/:levelID（此前 0 调用）', () => {
    expect(client).toMatch(/function fetchShareCard\(levelID: number\)/)
    expect(client).toContain('`/share/card/${levelID}`')
  })

  it('入口组件生成码后复制带 share_code 的落地页链接，且不碰微信 SDK/奖励', () => {
    expect(card).toContain('fetchShareCard(props.levelId)')
    expect(card).toContain('buildShareInviteUrl(code.value)')
    expect(card).toContain('uni.setClipboardData')
    // 合规守卫：不得出现微信 SDK 能力或分享奖励诱导。
    expect(card).not.toMatch(/wx\.|onShareAppMessage|邀请奖励|分享得|分享奖励/)
  })
})
