// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 反应 aoe_radius 的展示口径（纯显示辅助，不参与结算）。
 *
 * 服务端 `/config.reactions` 的 `aoe_radius` 被三类空间机制共用：
 *  - corrosion_spread（spread_stacks > 0）：层数传播半径，只写腐蚀层数；
 *  - steam_burst / overheat：即时范围伤害的溅射半径；
 *  - burn_cloud：命中点持续 4 秒的火区半径（每秒 50% 反应伤害），不是溅射。
 * 只按 `spread_stacks === 0` 二分，会把燃烧云的 100 像素火区说成「溅射半径」。
 * 口径与 admin `reactionMechanicsText.ts` 的「火区」标注及引擎 triggerBurnCloud 一致。
 */

export type ReactionRadiusKind = 'spread' | 'splash' | 'burn_cloud'

export interface ReactionRadiusFields {
  key: string
  aoe_radius?: number | null
  spread_stacks?: number | null
}

/** 半径的实际消费者；无有效正半径时为 null（不显示半径）。 */
export function reactionRadiusKind(r: ReactionRadiusFields): ReactionRadiusKind | null {
  const radius = Number(r.aoe_radius ?? 0)
  if (!Number.isFinite(radius) || radius <= 0) return null
  if (Number(r.spread_stacks ?? 0) > 0) return 'spread'
  if (r.key === 'burn_cloud') return 'burn_cloud'
  return 'splash'
}

const RADIUS_TITLE: Record<ReactionRadiusKind, string> = {
  spread: '传播半径',
  splash: '溅射半径',
  burn_cloud: '火区半径',
}

/** 图鉴用整段文案（如「火区半径 100」）；无半径返回空串。 */
export function reactionRadiusText(r: ReactionRadiusFields): string {
  const kind = reactionRadiusKind(r)
  if (!kind) return ''
  return `${RADIUS_TITLE[kind]} ${Number(r.aoe_radius)}`
}
