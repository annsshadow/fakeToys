// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 界面用词表（2026-10-21 P6-5）。
 *
 * # 为什么要有这个文件
 *
 * 此前「货币名」这个映射在**三个页面各写一份**
 * （`battle.vue` / `me.vue` / `signin.vue`），三份的内容**已经不一样了**：
 * 一份多一个道具名、一份少一个。
 *
 * 后果不是「重复代码不好看」，而是：改一个货币名要改三处，
 * 漏一处就出现「同一个东西在两个页面叫两个名字」——
 * 而玩家会以为那是**两种东西**。
 *
 * 同样的问题还有一处更隐蔽的：服务端返回的**英文 key** 直接上屏
 * （宝石品质 `gray` / `blue`、词条 `attack` / `crit`），
 * 玩家看到的是 `gray` 而不是「灰」。未知值一律回落成
 * 「原始 key」—— 那比中文差，但**至少不撒谎**（它确实不认识）。
 *
 * 技能「命中施加什么元素、叠几层」这类文案同样只在这里定义一份，
 * 技能图鉴与背包技能库共用，避免两个页面说成两种口径。
 */

import { ELEMENT_NAME, ELEMENT_ORDER, type Element } from '@/game/elements'

/** 货币 / 道具的中文名。 */
const CURRENCY_NAME: Record<string, string> = {
  coin: '金币',
  gem: '钻石',
  energy: '体力',
  keys: '钥匙',
  revive_token: '复活币',
  mastery_reset: '专精重铸券',
  gem_wash_token: '宝石洗练券',
}

/**
 * 货币 / 道具的中文名。
 *
 * 未知值**原样返回**（不吞掉服务端新增的种类）——
 * 吞掉的话，新加一种道具在界面上会显示成空白，
 * 而空白看起来像「数量是 0」。
 */
export function currencyName(k: string): string {
  return CURRENCY_NAME[k] ?? k
}

/**
 * 商城产出 key 的中文名（单一来源）。
 *
 * 商城页此前自己写了一份 `PAYLOAD_CN`（续战令 / 专精点重置 / 洗练石），
 * 与背包道具清单和本文件的 `currencyName`（复活币 / 专精重铸券 / 宝石洗练券）
 * 冲突 —— 同一个道具在两个页面叫两个名字，玩家会以为买到的不是同一样东西。
 *
 * 这里除 `gem_instance`（产出的是「一颗实体宝石」而非可计数货币，文案自带数量）
 * 之外一律委托 `currencyName`，确保道具名只有一份定义。未知 key 原样返回。
 */
const PAYLOAD_EXTRA_NAME: Record<string, string> = {
  gem_instance: '随机宝石 1 颗',
}

export function payloadName(k: string): string {
  return PAYLOAD_EXTRA_NAME[k] ?? currencyName(k)
}

/**
 * 邮件周期的中文名（key 与服务端 `mail.go` 的 `mailPeriods` 一致：
 * daily / weekly / onetime）。服务端下发的是英文 key，直接上屏会让
 * 玩家看到 "daily" 而不是「每日」。统一收敛到这里，避免每个页面各写一份。
 * 未知值原样返回（不吞掉服务端新增的周期）。
 */
const PERIOD_NAME: Record<string, string> = {
  daily: '每日',
  weekly: '每周',
  onetime: '一次性',
}

export function periodName(p: string): string {
  return PERIOD_NAME[p] ?? p
}

/**
 * 战报回放哈希的统一叫法（单一来源）。
 *
 * 同一个服务端 `replay_hash` 此前在三个页面有三个名字：
 * 战报页/战斗页叫「回放哈希」，我的页挑战结果叫「重放哈希」，
 * 养成差值对照直接把英文 `hash：` 上屏。玩家对照验真时看到两个
 * 不同的中文名，会以为它们是两种东西。动作词「重放」不变，
 * 但**这份产物**只有这一个名字。
 */
export const REPLAY_HASH_NAME = '回放哈希'

/**
 * 装备部位的中文名（单一来源）。
 *
 * key 与服务端 `SeedEquipment.Slot` 一致（weapon/helmet/armor/gloves/boots/charm）。
 * 此前背包与装备图鉴各写一份，而且**已经不一致**：
 * `armor` 一处叫「护甲」一处叫「胸甲」，`charm` 一处叫「挂件」一处叫「护符」。
 * 同一件装备的部位在两页是两个名字，玩家会以为是两个不同的部位。
 * 口径取多数（背包 / 运营后台 / 服务端注释）：护甲 / 挂件。
 * 未知部位原样返回，不吞掉服务端新增种类。
 */
const SLOT_NAME: Record<string, string> = {
  weapon: '武器',
  helmet: '头盔',
  armor: '护甲',
  gloves: '手套',
  boots: '靴子',
  charm: '挂件',
}

export function slotName(s: string): string {
  return SLOT_NAME[s] ?? s
}

/**
 * 服务端 evidence / based_on 里 `source` 标识的中文名（单一来源）。
 *
 * 服务端把这些标识当机器可读契约下发（`advice_action.go`、`recommendation_impact.go`、
 * `recommendations.go` 的 `Source:` 字面量），直接把英文标识渲染给玩家就是
 * 「依据：battle_records」「battle_records · 7d」这种看不懂的文本。
 *
 * 只在展示层翻译，**不改服务端标识**。未知标识原样返回：
 * 新加的数据源应该以英文原文暴露出来（fail loud），而不是被吞成空串或「未知」。
 */
const SOURCE_NAME: Record<string, string> = {
  battle_records: '战报',
  'battle_records.elements_used': '战报·元素使用',
  'battle_records.reactions_used': '战报·反应触发',
  user_skills: '技能持有',
  user_equipment: '装备持有',
  'build.attacker': '当前出战配置',
  'domain.damage.go': '伤害公式',
  battles: '对战记录',
  dashboard: '总览面板',
  profile: '账号档案',
  config: '配置',
  '/config': '配置',
  'config/store': '本地配置',
  rule_only: '纯规则',
  'source=battle': '来源：战斗页',
  'source=reactions': '来源：反应图鉴',
}

export function sourceName(s: string): string {
  if (!s) return s
  const known = SOURCE_NAME[s]
  if (known) return known
  // 带版本号的配置标识要解析前缀 + 版本，而不是只做精确查表：
  // `config:v12` / `/config(v=abc)` → 「配置 v12」/「配置 vabc」。
  const m = /^\/config\(v=([^)]*)\)$/.exec(s) ?? /^config:(.*)$/.exec(s)
  if (m) {
    const ver = (m[1] ?? '').replace(/^v/, '')
    return ver ? `配置 v${ver}` : '配置'
  }
  return s
}

/** 服务端 evidence 的 `window` 标识 → 中文（`all` / `profile` 也在服务端实际使用）。 */
const WINDOW_NAME: Record<string, string> = {
  '7d': '近 7 日',
  '30d': '近 30 日',
  '1d': '今日',
  current: '当前',
  now: '当前',
  all: '累计',
  profile: '账号档案',
}

export function windowName(w: string): string {
  return WINDOW_NAME[w] ?? w
}

/** `based_on` 数组 → 上屏文本：逐项走 sourceName，` · ` 分隔。 */
export function basedOnNames(list: readonly string[] | null | undefined): string {
  return (list ?? []).map((s) => sourceName(s)).join(' · ')
}

/**
 * 奖励 JSON → 上屏文本。服务端下发的是英文 key（coin / gem / ...），
 * 直接上屏会显示 "coin ×100"，玩家看不懂；统一走 currencyName 翻成中文。
 * 未知 key 原样返回（不吞掉后端新增道具），非法 JSON 静默为空。
 */
export function rewardLabel(json: string): string {
  try {
    const raw = JSON.parse(json) as Record<string, number>
    return Object.entries(raw).map(([k, v]) => `${currencyName(k)} ×${v}`).join('，')
  } catch {
    return ''
  }
}

/** 宝石品质的中文名（key 与服务端 `domain.GemQualities` 一致）。 */
const QUALITY_NAME: Record<string, string> = {
  gray: '灰',
  blue: '蓝',
  purple: '紫',
  red: '红',
  gold: '金',
}

/** 宝石品质的中文名；未知品质原样返回（不要吞掉后端新增的档位）。 */
export function qualityName(q: string): string {
  return QUALITY_NAME[q] ?? q
}

/** 宝石词条的中文名。 */
const AFFIX_NAME: Record<string, string> = {
  attack: '攻击',
  crit: '暴击',
  crit_multiplier: '暴击倍率',
  element_coef: '元素系数',
  reaction_mult: '反应倍率',
  element_cap: '元素层数',
  heat_cap: '热量上限',
  armor: '护甲',
  skill_damage: '技能伤害',
}

/** 宝石词条的中文名；未知词条原样返回。 */
export function affixName(a: string): string {
  return AFFIX_NAME[a] ?? a
}

/**
 * 宝石属性 → 图标底座配色类（2026-11-17 全物品视觉化）。
 *
 * 用元素色系给属性一个「家族感」锚点（攻击→焰、暴击→雷、生存→中性），
 * 颜色本身不承载语义 —— 只让 8 种属性在长列表里能被扫读。
 * gems 图鉴页与背包页共用这一份映射；未映射的属性回退中性底座。
 */
export function gemAttrBadge(a: string): string {
  const map: Record<string, string> = {
    attack: 'badge-fire',
    element_coef: 'badge-kinetic',
    crit: 'badge-lightning',
    reaction_mult: 'badge-corrosion',
    element_cap: 'badge-ice',
    heat_cap: 'badge-fire',
    skill_damage: 'badge-ice',
    // armor 不映射 → 中性默认
  }
  return map[a] ?? ''
}

/**
 * 宝石品质 → 图标配色类。品质档位（灰/蓝/紫/红/金）与品质名的
 * 中英文 key 同源（QUALITY_NAME），未知品质回退中性。
 */
export function gemQualityBadge(q: string): string {
  const map: Record<string, string> = {
    gray: '',
    blue: 'badge-rare',
    purple: 'badge-epic',
    red: 'badge-fire',
    gold: 'badge-legendary',
  }
  return map[q] ?? ''
}

/**
 * 技能命中时施加的元素与层数文案（单一来源）。
 *
 * 技能表里 `apply_element` 是**引擎真正施加**的元素，可能与技能自身元素不同
 * （如「腐蚀电弧」是电系技能，但命中施加的是毒）；`apply_stacks` 为层数。
 * 空元素或未知元素一律写「不施加元素」，不硬套技能自身元素。
 */
export function applyElementText(applyElement: string, stacks: number | string | null | undefined): string {
  const el = applyElement as Element
  if (!el || !(ELEMENT_ORDER as readonly string[]).includes(el)) return '不施加元素'
  const n = Number(stacks) || 0
  if (n <= 0) return `施加${ELEMENT_NAME[el]}`
  return `施加${ELEMENT_NAME[el]} ×${n} 层`
}
