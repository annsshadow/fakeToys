// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t535 ③ 反应命中档位标签（克制 / 抗性 / 免疫）。
 *
 * 编排层的 reactionFlash cue 已经带 tier（2 克制 / 1 抗性 / 0 免疫），
 * 但玩家只能从边缘闪的颜色深浅去猜。这里把它翻成一行明确的文字，
 * 颜色复用 REACTION_FLASH_COLOR 的同一套语义色，判据不重写。
 */
import { REACTIONS, type ReactionKey } from '@/game/elements'

/** 档位语义色：与 canvas.ts 的 REACTION_FLASH_COLOR 同源语义。 */
export const REACTION_TAG_COLOR: Record<ReactionTag, string> = {
  克制: '#7ee787',
  抗性: '#8b949e',
  免疫: '#58a6ff',
}

export type ReactionTag = '克制' | '抗性' | '免疫'

export interface ReactionHint {
  tag: ReactionTag
  text: string
  color: string
}

/** tier 归一：NaN/越界一律夹到合法档位，绝不产出 undefined 文案。 */
function normalizeTier(tier: number): 0 | 1 | 2 {
  if (!Number.isFinite(tier)) return 1
  if (tier >= 2) return 2
  return tier >= 1 ? 1 : 0
}

function tagOf(tier: 0 | 1 | 2): ReactionTag {
  return tier === 2 ? '克制' : tier === 1 ? '抗性' : '免疫'
}

/**
 * @param reaction 反应 key（如 steam_burst）；未知 key 回退原文，不吞数据
 * @param tier     编排层给的档位（2 克制 / 1 抗性 / 0 免疫）
 */
export function reactionHint(reaction: string, tier: number): ReactionHint {
  const t = normalizeTier(tier)
  const tag = tagOf(t)
  const name = REACTIONS[reaction as ReactionKey]?.name ?? reaction
  return { tag, text: `${name} · ${tag}`, color: REACTION_TAG_COLOR[tag] }
}
