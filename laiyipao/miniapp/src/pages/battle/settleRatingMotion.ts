// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t535 ③ 结算星级入场节奏（纯计算，便于逐像素无关的白盒测试）。
 *
 * 为什么不让页面自己按 stars 写三元表达式：以后星级档位/错峰节奏调整时，
 * 这里一处改动即可被测试钉住，页面只负责把返回值绑到 class/style 上。
 */
export interface RatingMotion {
  className: string
  /** 三颗星各自的 animation-delay（ms），reduced-motion / 0 星时为全 0。 */
  starDelaysMs: number[]
}

/** 逐星错峰间隔：星级越高节奏越足，但只有 ≤2 星用较轻的节拍。 */
const STAGGER_MS: Record<1 | 2 | 3, number> = { 1: 0, 2: 55, 3: 70 }
/** 恒为三个槽位：模板 v-for="i in 3"，off 的那颗也拿延迟（只是看不见）。 */
const STAR_SLOTS = 3

function clampStars(stars: number): 0 | 1 | 2 | 3 {
  if (!Number.isFinite(stars)) return 0
  const n = Math.trunc(stars)
  if (n <= 0) return 0
  return n >= 3 ? 3 : (n as 1 | 2)
}

/**
 * @param stars         服务端结算返回的星级（NaN/越界夹到 0..3）
 * @param reducedMotion 系统/本地 reduced-motion 开关
 */
export function settleRatingMotion(stars: number, reducedMotion: boolean): RatingMotion {
  const n = clampStars(stars)
  // 0 星没星可亮，不表演；reduced-motion 下直接静态（无障碍红线）。
  if (n === 0 || reducedMotion) {
    return { className: 'rating-static', starDelaysMs: new Array(STAR_SLOTS).fill(0) }
  }
  const stagger = STAGGER_MS[n]
  return {
    className: `rating-gain-${n}`,
    starDelaysMs: Array.from({ length: STAR_SLOTS }, (_, i) => i * stagger),
  }
}
