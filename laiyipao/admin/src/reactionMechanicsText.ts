// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// R31：Wiki 反应机制字段的**纯显示辅助**。
// 把服务端 /config 下发的三个机制字段转成玩家可读文案；零/缺失/非法值
// 统一返回 MECHANISM_EMPTY，绝不输出 "0" / "NaN" / "undefined" / 空串。
// 诚实边界：这些只是既有机制参数的展示，不参与结算 / replay_hash / score。

import { MECHANISM_EMPTY } from "@/enemyMechanicsText"

export { MECHANISM_EMPTY }

/** 正数（有限数）原样返回，其余（0/null/undefined/负数/NaN/∞）返回 null。 */
function positive(v: number | null | undefined): number | null {
  if (v == null || typeof v !== "number" || !Number.isFinite(v) || v <= 0) return null
  return v
}

/** spread_stacks：层数传播量，正整数显示「传播 N 层」。 */
export function spreadStacksText(v: number | null | undefined): string {
  const n = positive(v)
  if (n === null || !Number.isInteger(n)) return MECHANISM_EMPTY
  return `传播 ${n} 层`
}

/** armor_shred_permille：削甲比例，单位是千分比，直接显示 N‰（150 → 150‰，即 15%）。 */
export function armorShredText(v: number | null | undefined): string {
  const n = positive(v)
  if (n === null) return MECHANISM_EMPTY
  return `${n}‰`
}

/** knockback：击退位移，服务端定点 ×1000，显示像素 = 值 / 1000（4000 → 4px）。 */
export function knockbackText(v: number | null | undefined): string {
  const n = positive(v)
  if (n === null) return MECHANISM_EMPTY
  const px = Math.round((n / 1000) * 1000) / 1000
  return `${px}px`
}

/**
 * aoe_radius：非零半径的**实际消费者不是同一种东西**。
 *
 * `/config` 的 `aoe_radius` 是公开契约字段，但同一列被三类机制共用：
 *  - steam_burst / overheat：即时范围伤害半径（`triggerReactionAoe`）；
 *  - corrosion_spread：层数传播半径（`triggerCorrosionSpread`，只写层数、不造成伤害）；
 *  - burn_cloud：持续火区半径（`triggerBurnCloud`，4 秒、每秒该次反应伤害的 50%）。
 *
 * 只显示裸数字会把后两者读成「有溅射伤害」—— 数字相同也不代表机制相同。
 * 零/缺失一律「单体」（与修前的 `row.aoe_radius || '单体'` 同口径）；负数/非数也按
 * 「单体」处理（服务端下发不会出现，但绝不让 NaN/undefined 上屏）。
 *
 * 命名：`@/skillMechanicsText` 已导出单参的 `aoeRadiusText(v)`（技能表「范围 N」），
 * 两处同名会撞车，所以反应侧用 `reactionAoeRadiusText(key, v)`。
 */
export function reactionAoeRadiusText(key: string, v: number | null | undefined): string {
  const n = positive(v)
  if (n === null) return "单体"
  if (key === "burn_cloud") return `${n}（火区）`
  if (key === "corrosion_spread") return `${n}（传播）`
  return String(n)
}
