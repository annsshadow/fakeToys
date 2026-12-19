// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t535 ④ 体力门禁的反馈文案（纯计算）。
 *
 * 现状：stage.vue 体力不足时只 `uni.showToast` 一下就没了，按钮没有任何变化，
 * 玩家连点看到的是「页面纹丝不动」，也不知道差多少。这里产出可常驻在按钮
 * 旁边的一行字，数字全部来自真实钱包/关卡配置，不写死。
 */
export interface EnergyGateFeedback {
  blocked: boolean
  text: string
}

/** 非数/负数一律夹到 0：钱包异常时也绝不把 NaN 写进 UI 文案。 */
function clampCost(n: number): number {
  return Number.isFinite(n) ? Math.max(0, Math.trunc(n)) : 0
}

/**
 * @param cost   本次进入需要的体力（关卡 energy_cost）
 * @param energy 当前钱包体力
 */
export function energyGateFeedback(cost: number, energy: number): EnergyGateFeedback {
  const need = clampCost(cost)
  const have = clampCost(energy)
  // 0 体力消耗 = 免费关，或异常配置 → 不拦，也不产出「还需 0」这种噪音。
  if (need <= 0 || have >= need) return { blocked: false, text: '' }
  const short = need - have
  return {
    blocked: true,
    text: `体力不足：本次 ${need}，当前 ${have}，还需 ${short} 体力`,
  }
}
