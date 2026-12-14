// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 战斗引擎 —— 固定 60Hz 步进 + 确定性 + 事件队列。
 *
 * 三条铁律（违反其一 I-6 立即失效）：
 *  1. 全部数学用 bigint 定点整数（fixed.ts）
 *  2. 全部随机走 BattleRng（lcg.ts），禁止 Math.random
 *  3. 固定步长推进，不依赖真实时间（渲染层可丢帧，但逻辑不可变速）
 *
 * 表现层通过 drainEvents() 取事件做动画，不直接读引擎内部状态。
 */

import { BattleRng, fnv1a64, hex16 } from './lcg'
import { DEFAULT_SCORE_RULES, damageScore, killScore, type ScoreRules } from './score'
import {
  PERMILLE,
  ELEMENT_PER_STACK_BASE,
  mulDiv,
  maxBig,
  minBig,
  clampInt64,
  applyArmor,
  MAX_RESIST,
} from './fixed'
import {
  ELEMENT_ORDER,
  REACTIONS,
  REACTION_ORDER,
  type Element,
  type ReactionKey,
} from './elements'
import {
  Defender,
  resolveHit,
  applyElementStacks,
  type Attacker,
  type HitResult,
} from './damage'
import {
  HeatSystem,
  CardDeck,
  rollWaveCards,
  type Card,
  type EquippedSkill,
  type AttributeEffect,
  type MechanicEffect,
  ACTIVE_SLOTS,
} from './heatmap'
import { Terrain, BASE_X, BASE_Y, FIELD_W, FIELD_H, toFixed } from './terrain'
import { DEFAULT_TUNING, type GameTuning } from './tuning'
import type {
  Enemy,
  EnemyDef,
  FloatText,
  GeneratedLevel,
  Projectile,
  ReplayEvent,
  ReplayEventType,
  SkillDef,
} from './types'

/** R15 逐次反应旁路记录的单条结构（展示性归因，不进 replay_hash） */
export interface ReactionTimelineEvent {
  wave: number
  tick: number
  reaction: ReactionKey
  // R15 wire 契约：后端 ReactionTimelineEvent json tag 是 enemy_uid（snake_case）。
  // 上报 camelCase 会被后端 fail loud 判为 enemy_uid<1 → settle 500。
  enemy_uid: number
  damage: number
}

/** 上限 200：超出保留最早 200 条并置 truncated */
const REACTION_TIMELINE_LIMIT = 200

/** R24 只读敌人元素层快照的单条结构（展示性预判，不进 replay_hash、不写回引擎） */
export interface ElementLayerHudRow {
  uid: number
  defId: number
  name: string
  hp: number
  maxHp: number
  stacks: Partial<Record<Element, number>>
  elementCap: number
}

/**
 * 回放前缀的 **S 段**（技能槽配置）—— 抽成纯函数。
 *
 * 格式：每槽一条 `slot:skillId:baseDamage:applyStacks:heatCost`，按**字符串**升序，逗号连接。
 *
 * ## 为什么要抽出来（第 56 轮）
 *
 * 服务端要独立重算这个串来校验上报（见 `server/internal/domain/replayskills.go`）。
 * 两端格式一旦漂移，合法玩家的每一局都会被判成作弊 —— 而且是那种
 * 「客户端、服务端、e2e 全绿，只有真机玩家被拒」的漂移，极难定位。
 *
 * 所以这个串进了 `server/testdata/formula_vectors.json`：
 * Go 与 TS 两侧的测试读**同一个**字面期望值。
 *
 * 顺带一提：`.sort()` 无参数时按 UTF-16 码元比较，所以 `10:...` 排在 `2:...` 前面。
 * Go 侧必须用 `sort.Strings` 才等价 —— 写成按槽位数值排会锁死 10 槽以上的玩家。
 */
export function replaySkillsSegmentOf(
  skills: readonly Pick<EquippedSkill, 'slot' | 'skillId' | 'baseDamage' | 'applyStacks' | 'heatCost'>[]
): string {
  return skills
    .map((s) => `${s.slot}:${s.skillId}:${s.baseDamage}:${s.applyStacks}:${s.heatCost}`)
    .sort()
    .join(',')
}

export interface ReactionSplashResult {
  /** 经过护甲后的基准溅射伤害（用于 hit 事件与得分；护盾吸收不减这个数） */
  damage: bigint
  shieldBroken: boolean
  killed: boolean
}

/**
 * 反应溅射的纯落血函数（t41）。
 *
 * 输入 splash 已经是 reactionDamage >> 2（25%），这里**只**做
 * 护甲 → 护盾 → 扣血。绝不调用 resolveHit：那条路的 direct 段会再乘
 * DIRECT_WEIGHT(400‰)，25% 就变成 10%（默认 Attack=100 是 11%）。
 * 也不掷骰、不暴击、不写元素层数、不触发反应 —— 固定性由「无随机」保证。
 *
 * 与 Go 侧 domain.ApplyReactionSplash 逐行等价，绝对值由
 * server/testdata/formula_vectors.json 的 reaction_splash.cases 锁定。
 */
export function applyReactionSplash(def: Defender, splash: bigint): ReactionSplashResult {
  const res: ReactionSplashResult = { damage: 0n, shieldBroken: false, killed: false }
  if (splash <= 0n) return res
  let remaining = applyArmor(splash, def.armorPermille)
  if (remaining <= 0n) return res
  res.damage = remaining

  if (def.shield > 0n) {
    const absorbed = minBig(def.shield, remaining)
    def.shield -= absorbed
    remaining -= absorbed
    if (def.shield === 0n) res.shieldBroken = true
  }
  if (remaining > 0n) {
    def.hp -= remaining
    if (def.hp <= 0n) {
      def.hp = 0n
      res.killed = true
    }
  }
  return res
}

export const TICK_HZ = 20

/**
 * `card_picks` 的「弃过牌」负编码基址（第 66 轮引入，第 159 轮重写）。
 *
 * 取值语义：
 *   0/1/2        普通取牌（无弃牌），下标是取牌当次的手牌下标
 *   -1           整波跳过（无弃牌）
 *   -(3+code)    本波弃过牌；code ∈ [0, PICK_CODE_MAX]，见下方枚举
 *
 * # 为什么重写（第 159 轮）
 *
 * 旧编码（-3..-5 弃+取、-6..-8 弃+跳）有两个致命缺陷：
 *
 *  1. 表达不了「弃的是哪一张」—— 重放侧固定弃 hand[0]，
 *     而线上 UI 允许弃任意一张；弃了非首张的正常玩家必然失配。
 *  2. 表达不了「弃多于一张」——「快速装填」卡（每波弃牌次数 +1）
 *     让 discardsLeft > 1 成为正常玩法。
 *
 * 新编码把弃牌集合写成**手牌位掩码**：一个 code 同时携带
 * 「弃了原手牌的哪几张」+「（不弃完时）取剩余第几张 / 跳过」。
 *
 * # 枚举（两端必须逐位一致，由 card_picks_contract 测试锁死）
 *
 * 按 mask 升序（bit i = 原手牌第 i 张被弃），每个 mask 的 code 区间
 * 依次排列：
 *
 *   mask       剩余    选择数     code
 *   0 (不弃)   3 张    4          0..3
 *   1 (弃0)    2 张    3          4..6
 *   2 (弃1)    2 张    3          7..9
 *   3 (弃0,1)  1 张    2          10..11
 *   4 (弃2)    2 张    3          12..14
 *   5 (弃0,2)  1 张    2          15..16
 *   6 (弃1,2)  1 张    2          17..18
 *   7 (弃全)   0 张    1          19
 *
 * 每个 mask 内部的「选择」按 取剩余第 0 张、第 1 张、…、不取 排列。
 * `PICK_CODE_MAX = 19`；`PICK_MIN = -(3+19) = -22` 即服务端 CardPickMin。
 *
 * ⚠️ mask=0 的 code（-3..-6）是**冗余编码**（与 0/1/2/-1 语义重合）：
 * 引擎不会产出它，但解码端必须接受 —— 于是负值域连成一段
 * [-22..-3]，两端校验可以写成区间判据（-1 单独一个值）。
 *
 * ⚠️ 编码**必须恒为负**，否则与普通手牌下标撞车（第 66 轮踩过：
 * 第一版 `base - handIdx`（base=2）把「弃+取0」编码成 2，与合法下标撞车，
 * 单测全绿而跨侧失配）。
 */
export const PICK_CODE_BASE = 3

/** code 的合法上界（第 159 轮枚举表的最后一项）。 */
export const PICK_CODE_MAX = 19

/**
 * `card_picks` 条目的合法取值下界（第 66 轮）。
 *
 * 导出给边界与契约测试共用，避免三处各写一份魔数。
 */
export const PICK_MIN = -(PICK_CODE_BASE + PICK_CODE_MAX) // = -22

/** 3 位掩码的 popcount。 */
function pickPopcount(m: number): number {
  return (m & 1) + ((m >> 1) & 1) + ((m >> 2) & 1)
}

/** mask 下「选择」的个数：取剩余每张各一种 + 不取（跳过）。 */
function pickChoiceCount(mask: number): number {
  return 3 - pickPopcount(mask) + 1
}

/**
 * 把（弃牌掩码, 选择）编码成 code（两端一致，见 PICK_CODE_BASE 枚举表）。
 *
 * `take ∈ [0, 剩余张数-1]` 表示「取剩余的第 take 张」（剩余手牌保持原序）；
 * `take = -1` 表示不取（跳过）。
 */
export function encodeDiscardCode(mask: number, take: number): number {
  let code = 0
  for (let m = 0; m < mask; m++) code += pickChoiceCount(m)
  return code + (take < 0 ? pickChoiceCount(mask) - 1 : take)
}

/**
 * 解码 code。返回 `{ mask, take }`（take = -1 表示不取）；越界返回 null。
 */
export function decodeDiscardCode(code: number): { mask: number; take: number } | null {
  if (!Number.isInteger(code) || code < 0 || code > PICK_CODE_MAX) return null
  for (let mask = 0; mask < 8; mask++) {
    const n = pickChoiceCount(mask)
    if (code < n) return { mask, take: code === n - 1 ? -1 : code }
    code -= n
  }
  /* v8 ignore next -- code ≤ PICK_CODE_MAX 时循环必然已返回 */
  return null
}
/**
 * 每 tick 的毫秒数。
 *
 * ⚠️ 必须是整数：BigInt(TICK_MS) 在 TICK_MS 为小数时会直接抛
 * RangeError，而 1000/60 = 16.666… 正是一个小数。
 *
 * 固定步长常用做法是把 tick 间隔取整：这里取 50ms（20Hz 逻辑步），
 * 渲染层做插值。宁可步长粗一点，也不要引入浮点时间 ——
 * 浮点时间会让回放哈希在跨设备时漂移。
 */
export const TICK_MS = 50

/** burn_cloud 火区持续时长（毫秒）。产品假设：4 秒。 */
export const BURN_CLOUD_MS = 4000
/** burn_cloud 火区每秒伤害占生成时 reactionDamage 的比例（千分比）：50%。 */
export const BURN_CLOUD_DPS_PERMILLE = 500

/**
 * 漏怪推进伤害的分母：漏怪伤害 = base_hp / LeakDamageDivisor。
 *
 * ⚠️ 曾经的实现是拿**敌人自己的血量**当漏怪伤害
 * （pplyArmor(e.maxHp, ...)），于是血量调到 8 倍时漏一只就打死满血防线
 * （base_hp=1000、漏怪伤害 560~2080）。这让平衡空间被压成一条窄缝：
 * 血量低时全清、成长收益为 0；血量高时"漏一只即败"、同样没有成长空间。
 *
 * 取 10 的依据：base_hp=1000 时漏 10 只才归零，
 * 配合"漏怪会扣分"（击杀分拿不到）已经形成足够压力，
 * 不需要让单次失误直接终结战局。
 */
export const LeakDamageDivisor = 10n

/**
 * 输出位漏怪代价的分母（第 54 轮定稿）：`底血 × attack / LeakAttackerDivisor`。
 *
 * ## 为什么要改这条公式
 *
 * 内容表里 `attack` 是**平铺值**（8/10/28/35/45/60），而底血从 1000 涨到 14000。
 * 于是「有攻击力的敌人」只掉 6~60 点，相对底血几乎为零；
 * 而零攻击力的杂兵走 `breachDamage`，代价恒为底血的 1/10。
 *
 * **一只 boss 漏进防线的代价只有杂兵的 1/4 ~ 1/40**，没有哪条设计原则支持这个不对称。
 * 后果是护甲（只减漏怪伤害）吃满封顶 750‰ 也只多买 **3.66%** 血量 ——
 * 护甲、装备护甲、专精 armor 节点、宝石 armor 词条**全部买不到东西**。
 *
 * 改成随底血等比缩放后，**每关的相对代价一致**，护甲第一次在每一关都有分量。
 *
 * ## 分母怎么定的（1200 / 2400 / 3600 / 6000 / 12000 实测扫描，100 关 × 2 护甲档）
 *
 * | 分母 | 通关 | 护甲收益 | 掉血占比 | 前 30 关失败 |
 * |---|---|---|---|---|
 * | 基线(无缩放) | 100/100 | 3.66% | 5.33% | 无 |
 * | 1200 | 96/100 | 1.86% | 13.81% | 无 |
 * | 2400 | 96/100 | 1.60% | 13.50% | 无 |
 * | **3600** | **99/100** | **6.81%** | 12.23% | **无** |
 * | 6000 | 100/100 | 5.70% | 8.43% | 无 |
 * | 12000 | 100/100 | 3.48% | 5.11% | 无 |
 *
 * 取 **3600**：护甲收益比基线高 **86%**，前 30 关**无进度墙**，
 * 只有第 96 关失败（第 54 轮实测）。
 *
 * 更小的分母会让早期关卡被压垮：
 * | | 第 1 关（底血 1000） | 第 100 关（底血 14000） |
 * |---|---|---|
 * | 基线 boss 漏一次 | 60（6.0% 底血） | 60（0.4% 底血） |
 * | 平铺 ×5 | 300（**30%**） | 300（2.1%） |
 *
 * **平铺放大对早期关卡的伤害最大，与难度曲线完全相反** —— 入口关卡被压垮、
 * 终盘反而相对变轻。这是第 53 轮那次失败的核心教训。
 *
 * ## 与内容表的关系
 *
 * 隐含「最强敌人攻击力 = 60」（chalkqueen）。改内容表 `attack` 上限时
 * **必须同步这个分母**，否则最强输出位的相对代价会漂移，且不会有任何测试报错。
 */
export const LeakAttackerDivisor = 3600n

/**
 * 出场进度：**整数千分比** 0..SPAWN_PROGRESS_FULL。
 *
 * ⚠️ 敌人曾经用 0..1 的浮点记录出场进度、每 tick 累加 0.08，
 * 这直接违反项目的定点整数铁律（README 六个工程约束第 2 条）。
 *
 * 为什么它不只是"风格问题"：这个值决定敌人**何时开始移动、何时可被命中**，
 * 所以它会改变后续每一个 tick 的事件序列，进而改变 replayHash。
 * 而 IEEE 754 浮点加法的中间精度**没有跨实现保证** ——
 * 不同 V8 版本、不同 CPU 架构（x86 的 SSE 路径与 ARM 的实现不同）可能差 1 ulp。
 * 差 1 ulp 就可能让某个边界判定在两端落在不同一侧，
 * 于是 I-6 把这类关卡的正常对局判成伪造。
 *
 * 取 FULL=1000 / STEP=80 是为了**逐位等价**于原来的行为：
 * 80/1000 = 0.08，13 个 tick 达到满（12 个 tick 时 960 < 1000）。
 * 换成别的数值会让"敌人何时可被击中"的时刻整体平移，
 * 存量战报的哈希会失配。
 */
export const SPAWN_PROGRESS_FULL = 1000

/** 每 tick 的出场进度增量（80‰，等价于原来的 0.08）。 */
export const SPAWN_PROGRESS_STEP = 80

/**
 * MAX_BATTLE_TICKS 是战斗的绝对 tick 上限（30000 tick = 1500s = 25 分钟）。
 *
 * 到达即强制判负并结束，防止引擎因任何死锁而**永久挂死**。
 *
 * ⚠️ 实测踩过：第 22/33/34 关因「掩体挡弹丸 → 弹丸打不到敌人 →
 * 掩体永远打不破」的循环依赖，引擎永久停在 wave 阶段 ——
 * 12000 tick 只杀 2~17 只怪，命中率 1%，战斗不会自然结束。
 * 真机上那就是玩家盯着一个永远不结算的画面，体力也拿不回来。
 *
 * 那个具体缺陷已修，但**这类缺陷（循环依赖 / 几何互斥）无法靠读代码杜绝** ——
 * 本项目已经栽过三次（掩体充能路径几何互斥、刷怪毫秒当 tick、
 * 热量死区导致战斗停摆）。所以留一道兜底。
 *
 * 预算依据：实测最慢的合法关卡是第 100 关 594s = 11880 tick，
 * 30000 是它的 2.5 倍余量 —— 合法对局**不可能**触碰这个上限，
 * 因此它只会在真正死锁时触发。
 *
 * 与服务端的一致性：服务端对 duration_ms 的上界是 1800s（54000 tick），
 * 比这里宽 1.8 倍。宁可服务端更宽松 —— 否则会出现
 * "客户端因停滞结束了、服务端却认为时长非法"的不一致。
 */
export const MAX_BATTLE_TICKS = 30000

/** TICK_MS 的 bigint 形式，供定点运算直接使用 */
export const TICK_BIG = BigInt(TICK_MS)

/**
 * 场地/防线边界的**定点形式**（屋顶常量，第 158 轮性能整改）。
 *
 * ## 为什么必须预计算
 *
 * `toFixed(v)` 的实现是 `BigInt(Math.round(v * 1000))` —— 每次调用都
 * **新建一个 bigint 对象**。而战场这些边界值在 `updateProjectiles` /
 * `updateEnemies` 的 innermost loop 里被调用：
 *
 *   - `p.x > toFixed(FIELD_W)`：每个弹丸 × 每个子步进
 *   - `e.x > toFixed(BASE_X)`：每个敌人 × 每 tick
 *
 * 20Hz 逻辑下，同屏 16 敌 + 9 弹丸 × 2 子步 = 每 tick 数十次分配、
 * 每秒上千次 GC 压力 —— **全部算出同一个值**。
 *
 * 定点化之后这些位置只剩 bigint 比较，零分配。
 * 这些常数是 `toFixed(常量)`，语义与原写法**逐位等价**（不改变任何判定）。
 */
const FIELD_W_FIXED = toFixed(FIELD_W)
const FIELD_H_FIXED = toFixed(FIELD_H)
const BASE_X_FIXED = toFixed(BASE_X)
const BASE_Y_FIXED = toFixed(BASE_Y)
/** 掩体类地形挡弹的判定半径（100 逻辑单位）的定点形式，及其平方。
 *  平方也要预计算：否则 `withinTerrain` 每次调用会重复做一次 bigint 乘法。 */
const TERRAIN_BLOCK_R_FIXED = toFixed(100)
const TERRAIN_BLOCK_R2 = TERRAIN_BLOCK_R_FIXED * TERRAIN_BLOCK_R_FIXED

/**
 * 原地压缩数组：剔除不满足 `keep` 的元素，**保持剩余元素的相对顺序**，
 * 返回新长度。
 *
 * ## 为什么替代 `arr.filter(...)`
 *
 * 改前的主循环里每 tick 有 4 处 `this.xxx = this.xxx.filter(...)`：
 * `enemies`、`projectiles`、`floats`，外加 `pickTarget`/`checkProjectileHit`
 * 内部的临时 filter。`filter` 每次都**分配一个新数组**，而热循环里
 * 99% 的元素是保留下来的 —— 等于每 tick 为一个几乎相同的内容付一次
 * 完整拷贝 + 一次旧数组的 GC。
 *
 * 就地写指针只做赋值与一次 `length` 截断，零分配。
 *
 * ## ⚠️ 顺序敏感，不能换成 swap-remove
 *
 * 敌人的相对顺序会进 `checkProjectileHit` 的遍历顺序，进而决定
 * 「同一发弹丸同时进入两只敌人的命中圈时谁先被结算」——
 * 那会改变事件流与 `replayHash()`。
 *
 * 所以这里必须是**稳定压缩**（保留相对顺序），
 * 而不是「把末尾元素搬到空位」那种 O(1) 但不稳定的写法。
 */
function compactInPlace<T>(arr: T[], keep: (v: T) => boolean): number {
  let w = 0
  for (let r = 0; r < arr.length; r++) {
    const v = arr[r]
    if (keep(v)) {
      arr[w++] = v
    }
  }
  arr.length = w
  return w
}

/**
 * 坐标系约定（重要）：
 *  - 逻辑空间 0..FIELD_W（1000），与地形/关卡配置一致，服务端也用它
 *  - 引擎内部所有坐标是**定点整数**（逻辑值 × 1000）
 *
 * ⚠️ 混用这两者会让敌人瞬间穿过全场 —— 逻辑上 960 单位的距离，
 * 若误当成 960 个定点单位（实际 0.96 逻辑单位），移动速度会放大 1000 倍。
 * 所有从逻辑空间转换的地方必须走 terrain.toFixed()。
 */
export { toFixed } from './terrain'

export type BattlePhase = 'prepare' | 'wave' | 'card_select' | 'won' | 'lost'

export interface BattleConfig {
  level: GeneratedLevel
  enemies: Map<number, EnemyDef>
  skills: Map<number, SkillDef>
  equipped: EquippedSkill[]
  attacker: Attacker
  seed: number | bigint
  /**
   * 复活币给的**额外当前血量**（绝对值，未复活为 0n）。
   *
   * ## 为什么单列一个字段，而不是改 `level.base_hp`
   *
   * 漏怪伤害以 `baseHpMax` 为分母：
   *
   * ```
   * 普通怪：leakDamage = baseHpMax / LeakDamageDivisor
   * 攻击怪：leakDamage = baseHpMax * attack / LeakAttackerDivisor
   * ```
   *
   * 所以把 `base_hp` 抬到 1.5 倍时，血量 1.5B、每次漏怪扣 1.5B/10，
   * **可承受漏怪数恒为 LeakDamageDivisor**，加成被整个抵掉。
   * 第 148–152 轮复活币一直是这么做的，实测 100 关里 0 关翻盘
   * （见 README 已知边界第 16 条）。
   *
   * `baseHp`（当前）与 `baseHpMax`（上限）本来就是两个字段，
   * 加在 `baseHp` 上而**不动 `baseHpMax`**，才是真的「多扛 N 次漏怪」。
   *
   * ## ⚠️ 它进了 `replayHash()` 的 prefix（`|X` 段）
   *
   * 服务端**不重算** hash（只存），所以客户端改本地这一行就能白扛无数次漏怪。
   * 必须在 prefix 里 —— 与 `base_hp` 不同，它不在关卡里、也不由 `level.id` 决定。
   */
  extraBaseHp?: bigint
  /**
   * 可用的主动技能槽位数。
   *
   * ⚠️ 缺省必须等于 `ACTIVE_SLOTS`（4），**不得改变**。
   *
   * 缺省值决定重放哈希：绝大多数战报是 4 槽的，
   * 缺省一旦不是 4，历史战报全部重放不出原哈希。
   *
   * 只有玩家在专精树点了「额外插槽」（`MasteryEffect.ExtraSlots`）时
   * 才会 > 4，而那由服务端 `/mastery` 的 `total_slots` 下发。
   */
  activeSlots?: number
  /**
   * 分数规则。缺省用 DEFAULT_SCORE_RULES。
   *
   * ⚠️ 真实对局应当**从服务端 /config 的 score_rules 下发**，
   * 而不是用这里的默认值 —— 因为 star_targets 是服务端算的，
   * 客户端用自己的一份就会与门槛算法漂移（见 score.ts 的注释）。
   */
  scoreRules?: ScoreRules

  /**
   * 战斗节奏配置（第 158 轮）。
   *
   * 所有影响手感的**时间与速度**参数集中在这里。缺省 `DEFAULT_TUNING`。
   * 详见 tuning.ts —— 那里记录了每一档是怎么定的。
   *
   * ⚠️ 缺省必须是 DEFAULT_TUNING：本工程的重放不做跨版本的语义保证，
   * 但既有测试的地基（100 关平衡扫描、难度曲线）都是按它校准的。
   */
  tuning?: GameTuning
}

/** 引擎向外抛的事件 */
export type BattleEvent =
  | { type: 'fire'; slot: number; skillId: number }
  | { type: 'hit'; x: bigint; y: bigint; damage: bigint; crit: boolean }
  | {
      type: 'reaction'
      reaction: ReactionKey
      x: bigint
      y: bigint
      damage: bigint
      resisted: boolean
      /** 触发前敌人身上占优的元素（展示用，不进回放哈希） */
      existingElement?: Element | ''
      /** 本次弹丸携带的元素（展示用，不进回放哈希） */
      incomingElement?: Element | ''
    }
  | { type: 'kill'; x: bigint; y: bigint; boss: boolean }
  | { type: 'leak'; damage: bigint }
  | { type: 'wave_start'; index: number }
  | { type: 'wave_clear'; index: number }
  | { type: 'overheat' }
  /** 「隔热护罩」免疫了一次过热（与真正的 overheat 区分开） */
  | { type: 'card_heated' }
  /** 战斗到达绝对 tick 上限被强制结束（引擎停滞兜底） */
  | { type: 'stalemate' }
  | { type: 'card_offer'; cards: Card[] }
  | { type: 'card_taken'; card: Card }
  | { type: 'card_discarded'; card: Card }
  | { type: 'terrain'; kind: string; x: number; y: number }
  | { type: 'won'; score: number; stars: number }
  | { type: 'lost'; score: number }

/** 局内可变的攻方加成（由属性卡/机制卡累积） */
export interface Buffs {
  attackPermille: bigint
  elementCoefPermille: bigint
  critPermille: bigint
  elementCapBonus: bigint
  armorPermille: bigint
  pierceBonus: number
  chainBonus: number
  aoeBonus: number
  freeDiscard: number
  overheatGuard: number
}

function newBuffs(): Buffs {
  return {
    attackPermille: 0n,
    elementCoefPermille: 0n,
    critPermille: 0n,
    elementCapBonus: 0n,
    armorPermille: 0n,
    pierceBonus: 0,
    chainBonus: 0,
    aoeBonus: 0,
    freeDiscard: 0,
    overheatGuard: 0,
  }
}

export class BattleEngine {
  readonly cfg: BattleConfig
  readonly rng: BattleRng
  readonly heat = new HeatSystem()
  readonly deck = new CardDeck()

  phase: BattlePhase = 'prepare'
  tick: number = 0
  elapsedMs: number = 0
  /** 当前波次序号（0 基）。UI 显示"第 N 波"用。 */
  waveIndex = 0

  baseHp: bigint
  baseHpMax: bigint
  baseArmorPermille: bigint

  enemies: Enemy[] = []
  projectiles: Projectile[] = []
  floats: FloatText[] = []
  terrains: Terrain[] = []
  /**
   * burn_cloud 反应生成的持续火区（2026-12-15）。
   * 每秒伤害 = 生成时 reactionDamage × BURN_CLOUD_DPS_PERMILLE / 1000，
   * 按 tick 均摊；到时移除。不进 replay_skills 段，故不影响 I-6。
   */
  burnClouds: Array<{ x: bigint; y: bigint; radius: bigint; dps: bigint; remainingMs: number }> = []

  buffs: Buffs = newBuffs()
  skills: EquippedSkill[]

  /**
   * **开战前**构筑的 S 段，在构造那一刻冻结（第 64 轮）。
   *
   * ⚠️ 必须是字符串快照，不能靠「持有 skills 数组的旧引用」：
   * `applyCard` 走的是 `this.skills = this.skills.map(...)` —— 整体替换数组，
   * 元素是 `{...s, baseDamage: 新值}` 这样的**新对象**。
   * 所以旧引用指向的旧数组不会跟着变，但新数组的内容已经是升格后的 ——
   * 只要上报时读 `this.skills` 就一定会带上局内状态。
   */
  private readonly buildSnapshotSkills: string

  // 统计
  shots = 0
  hits = 0
  kills = 0
  leaked = 0
  reactionsCount = 0
  /**
   * R15 逐次反应旁路采集（展示性归因，绝不进 replay_hash / settleInput 权威字段）。
   * 仅保留最早 200 条；超出置 truncated，尾部丢弃以确保「哪一波先发生」可读。
   */
  private readonly reactionTimelineEvents: ReactionTimelineEvent[] = []
  private didTruncateReactionTimeline = false
  score = 0
  heatMax = 0

  elementsUsed: Record<string, number> = {}
  reactionsUsed: Record<string, number> = {}
  terrainUsed: string[] = []

  private events: BattleEvent[] = []
  private replay: ReplayEvent[] = []
  private uidSeq = 1
  private spawnQueue: Array<{ enemyId: number; atTick: number; uid: number }> = []

  /**
   * 「当前挡弹地形 + 其定点坐标」的**复用容器**（第 158 轮性能整改）。
   *
   * 每 tick 由 updateProjectiles 清空后重填，从来不被重建 ——
   * 连这个数组本身的分配都省了，只剩下每座地形一个小对象
   * （地形数通常 0~4，而它会被「弹丸 × 子步进」复用上百次）。
   */
  private readonly blockersFx: Array<{ terrain: Terrain; cx: bigint; cy: bigint }> = []

  /**
   * 本关总怪数（开波前即可确定，与随机无关）。
   *
   * 存在的原因：胜负判定必须与服务端口径一致。
   * 服务端 battle.go 的 `res.Win = result=="win" && kills >= MaxKillsFor(level)`，
   * 而引擎原先的「spawnQueue 空 && enemies 空」判定会把**漏掉的敌人**
   * 也算成清空（漏怪时 e.dead=true，随后被 filter 出 enemies 数组）。
   * 于是玩家撑住防线并清空全部波次、但过程中漏了 1 只怪时：
   * 客户端播通关动画、报 result='win'，服务端回 res.Win=false。
   * 体验上是「我明明打完了，为什么结算说没赢」。
   */
  readonly totalEnemies: number

  /** 当前可用的主动槽位数。见 BattleConfig.activeSlots 的缺省约定。 */
  readonly activeSlots: number

  /** 分数规则。缺省 DEFAULT_SCORE_RULES，实际对局应从服务端下发。 */
  readonly scoreRules: ScoreRules

  /**
   * 本局生效的节奏配置（第 158 轮）。
   *
   * ⚠️ 必须在构造早期落地：它是速度与时间的缩放源，下面 `skills` 的换算
   * 以及后续各处的定量都要读它。缺省 DEFAULT_TUNING。
   */
  readonly tuning: GameTuning

  /**
   * 无攻击力敌人漏进防线时的推进伤害。
   *
   * 取 base_hp 的 1/LeakDamageDivisor。Divisor 越大越宽容 ——
   * base_hp=1000、Divisor=10 时漏 10 只才归零，
   * 给玩家「失误几次还能救」的空间，而不是「漏一只就结束」。
   *
   * ⚠️ 它必须**只与关卡血量挂钩、与敌人血量无关**，
   * 否则调敌人血量会连带把生存难度也改了，
   * 两个变量纠缠在一起就没法单独调平衡。
   */
  private get breachDamage(): bigint {
    const d = BigInt(LeakDamageDivisor)
    return this.baseHpMax > 0n ? this.baseHpMax / d : 100n
  }

  constructor(cfg: BattleConfig) {
    this.cfg = cfg
    this.rng = new BattleRng(cfg.seed)
    this.tuning = cfg.tuning ?? DEFAULT_TUNING
    // 技能冷却在这里**一次性**换算（而不是每次重置冷却时再乘）：
    // 既让每 tick 的冷却扣减保持纯减法，也让 S 段与实际使用的值同源。
    //
    // ⚠️ `cooldownMs` 不进 replaySkillsSegmentOf（那里只用
    // slot/skillId/baseDamage/applyStacks/heatCost），所以这步不影响哈希。
    this.skills = cfg.equipped.map((s) => ({
      ...s,
      cooldownRemaining: 0,
      cooldownMs: Math.max(1, Math.round((s.cooldownMs * this.tuning.skillCooldownPermille) / 1000)),
    }))
    // 过热时长一次性落到 HeatSystem（见 heatmap.ts 的 overheatDurationMs 注释）
    this.heat.overheatDurationMs = this.tuning.overheatDurationMs
    // 上报用的 S 段在这里冻结 —— 早于任何 applyCard（第 64 轮）。
    this.buildSnapshotSkills = replaySkillsSegmentOf(this.skills)

    this.baseHpMax = BigInt(cfg.level.base_hp)
    // 复活币：加在**当前**血量上，`baseHpMax` 保持关卡原值。
    // 反过来写（抬高 baseHpMax）会把漏怪伤害一起抬高，等于什么都没给 ——
    // 理由见 BattleConfig.extraBaseHp 的注释。
    this.baseHp = this.baseHpMax + (cfg.extraBaseHp ?? 0n)
    this.baseArmorPermille = BigInt(cfg.level.armor_permille || 0)

    let total = 0
    for (const w of cfg.level.waves ?? []) {
      for (const sp of w.spawns) total += sp.count
    }
    this.totalEnemies = total
    // ⚠️ 缺省必须是 ACTIVE_SLOTS —— 改这个默认值会让所有 4 槽战报的
    // 重放哈希失配（绝大多数战报都是 4 槽的）。
    //
    // 只有玩家在专精树点了「额外插槽」（MasteryEffect.ExtraSlots）时才会 > 4，
    // 那个值由服务端 `/mastery` 的 `total_slots` 下发。
    this.activeSlots = cfg.activeSlots ?? ACTIVE_SLOTS
    this.scoreRules = cfg.scoreRules ?? DEFAULT_SCORE_RULES

    // 热量上限加成（专精 heat_cap + 宝石 gem_heat）。
    //
    // ⚠️ 此前**从未从攻方读入**，于是「热量上限」专精节点（16 个）
    // 与散热石宝石完全无效 —— 它们只进 I-7 评分。
    //
    // 放在构造器而不是每次读 cap 时加：capBonus 是 HeatMeter 的可变状态，
    // 而 heat_cap 攻方字段是本局常量，构造时注入一次最省。
    this.heat.capBonus = cfg.attacker.heatCapPermille

    for (const t of cfg.level.terrain ?? []) {
      this.terrains.push(new Terrain(t))
    }
  }

  // ---------- 生命周期 ----------

  /** 开始第一波 */
  start(): void {
    this.phase = 'wave'
    this.beginWave(0)
  }

  /**
   * 每波选中的手牌索引（-1 = 整波跳过）。
   *
   * ⚠️ 这是 I-6 重放闭环的最后一环：选牌会改变后续战斗
   * （技能升格 / 属性加成 / 机制词条），第三方拿不到这个序列
   * 就复现不出原局，验真会把正常对局判成伪造。
   *
   * 索引而非卡牌 id：同一关卡 + 同一种子 → 同样的手牌顺序 → 同样的索引。
   */
  cardPicks: number[] = []

  /**
   * 重放脚本：外部注入的选牌序列。
   *
   * 注入后引擎在进入 card_select 时**自动**按脚本决策，
   * 不再等待玩家输入 —— 这正是重放需要的无人值守模式。
   */
  private replayScript: number[] | null = null
  private replayScriptPos = 0

  /** 注入重放脚本。传 null 回到交互模式 */
  setReplayScript(picks: number[] | null): void {
    this.replayScript = picks
    this.replayScriptPos = 0
  }

  /**
   * 是否处于重放脚本模式。
   *
   * 外部驱动循环（如 replay.ts 的 runToEnd）必须先问这个：
   * 脚本模式下**不能**自己调 skipCards()，否则会抢在引擎的
   * 脚本决策之前把手牌丢掉 —— 表现为"脚本看起来完全没生效"。
   */
  hasReplayScript(): boolean {
    return this.replayScript !== null
  }

  /** R15：返回逐次反应旁路采集的快照（前 200 条，不进 replay_hash、不影响结算） */
  reactionTimeline(): ReactionTimelineEvent[] {
    return this.reactionTimelineEvents.slice()
  }

  /**
   * R24：当前场上存活敌人的元素层只读快照（展示性预判，不进 replay_hash）。
   * 只读取 this.enemies 与 stacks，返回深拷贝；层数 clamp 到当前 element_cap。
   */
  elementLayerHud(): ElementLayerHudRow[] {
    const cap = Number(this.currentAttacker().elementCap)
    return this.enemies.filter(e => !e.dead).map(e => {
      const stacks: Partial<Record<Element, number>> = {}
      for (const el of ELEMENT_ORDER) {
        const n = e.stacks.get(el) ?? 0n
        if (n > 0n) stacks[el] = Math.min(Number(n), cap)
      }
      return {
        uid: e.uid,
        defId: e.defId,
        name: e.name,
        hp: Number(e.hp),
        maxHp: Number(e.maxHp),
        stacks,
        elementCap: cap,
      }
    })
  }

  /** R27：本波推进只读快照（波次总数 / 场上存活 / 待出场）。纯展示派生，不进 replay_hash。 */
  waveProgressHud(): { waveIndex: number; waveTotal: number; onField: number; pending: number } {
    const spawns = this.cfg.level.waves?.[this.waveIndex]?.spawns ?? []
    const waveTotal = spawns.reduce((sum, sp) => sum + (Number(sp?.count) > 0 ? Number(sp.count) : 0), 0)
    return {
      waveIndex: this.waveIndex,
      waveTotal,
      onField: this.enemies.filter(e => !e.dead).length,
      pending: this.spawnQueue.length,
    }
  }

  /** 因超过 200 条而丢弃过尾部事件时为 true */
  reactionTimelineTruncated(): boolean {
    return this.didTruncateReactionTimeline
  }

  /** 取走并清空事件队列（渲染层调用） */
  drainEvents(): BattleEvent[] {
    const out = this.events
    this.events = []
    return out
  }

  private emit(e: BattleEvent): void {
    this.events.push(e)
  }

  private record(t: number, type: ReplayEventType, a: number, b = 0, c = 0): void {
    this.replay.push({ t, type, a, b, c })
  }

  /**
   * 计算本局回放哈希（I-6）。
   *
   * 哈希覆盖**全部影响结果的输入**，不只是"恰好发生的事件"：
   *   前缀 = 关卡 id + 攻方系数 + 技能槽配置
   *   主体 = 事件序列
   *
   * ⚠️ 为什么必须带前缀：若只哈希事件流，当一场战斗全是漏怪（kills=0）
   * 时事件里没有任何伤害数值 —— 此时改动攻击力、元素系数都不改变哈希，
   * 作弊者就能"换一套属性"而不被验真发现。前缀把这类改动纳入证伪范围。
   *
   * 注：种子不进前缀。种子的影响已经完整体现在事件流里
   * （刷怪洗牌、暴击滚点、命中次序），重复计入反而会让两端更难对齐。
   */
  /**
   * 回放前缀里的 **`S` 段**：本局装载的技能槽配置。
   *
   * 格式：每槽一条 `slot:skillId:baseDamage:applyStacks:heatCost`，按字符串升序，逗号连接。
   *
   * ## 为什么把它单独提出来（第 56 轮）
   *
   * `replayHash` 整体是 **无法**被服务端廉价校验的：
   * 它是 `fnv1a64(前缀;事件1;事件2;…)` 的单向哈希，
   * 而前缀里的 `A` 段取自 `currentAttacker()` —— 那个值含 `this.buffs.*`，
   * 是**战斗中选卡产生的加成**，服务端在结算时不知道。
   *
   * 但 `S` 段**不含 buff**，它完全由构筑决定：槽位、技能 id、
   * 底伤（技能等级已烘进去）、叠层、热量。
   * 服务端同样有这些数据，于是可以独立重算并比对。
   *
   * 它能抓住：
   * - 伪造 `base_damage`（即假报技能等级 —— 等级必须烘进底伤）
   * - 上报一套与 `user_skill_slots` 不同的技能
   * - 槽位错位
   *
   * 抓不到的：伪造 `A` 段（攻方系数）—— 那需要模拟，已记入 README 已知边界。
   *
   * ⚠️⚠️ 这里**只**服务于 `replayHash()`，不用于上报（第 64 轮修正）。
   *
   * 原注释写的是「这个字符串同时用于哈希与上报，必须是同一个来源」——
   * 那条假设是**错的**，且它把一个把绝大多数玩家判成作弊的缺陷正当化了。
   *
   * 两个用途需要的是**相反**的口径：
   *
   *   | 用途   | 该含什么                     | 为什么 |
   *   |--------|------------------------------|--------|
   *   | 哈希   | **含**局内状态（取牌升格后） | 否则取牌不改变哈希，「同种子不同操作得同哈希」成立，验真说谎 |
   *   | 上报   | **不含**局内状态（开战前构筑） | 服务端按 DB 重算，DB 里没有局内升格这回事 |
   *
   * 之前两处都调本方法（读 `this.skills`，会被 `applyCard` 就地升格），
   * 于是取过一张技能卡的正常对局上报 `0:1:120:2:20`，
   * 而服务端重算出 `0:1:100:1:20` → `ErrReplaySkillsMismatch` → 422。
   * `rollWaveCards` 固定把技能卡放在手牌下标 0，5 波各取 1 张时
   * 随机选命中技能卡的概率 ≈ 1-(2/3)^5 ≈ **86%**。
   */
  replaySkillsSegment(): string {
    return replaySkillsSegmentOf(this.skills)
  }

  /**
   * **上报给服务端的** S 段：开战前的构筑，不含任何局内升格（第 64 轮）。
   *
   * 与 `replaySkillsSegment()` 读同一个数组，但必须**在构造时冻结** ——
   * `applyCard` 会 `this.skills = this.skills.map(...)` 整体替换数组元素，
   * 所以持有旧数组的引用并不能免疫升格，必须在构造那一刻算出字符串。
   *
   * 守卫：`replay_skills_build_snapshot.test.ts`。
   */
  buildSnapshotSegment(): string {
    return this.buildSnapshotSkills
  }

  replayHash(): string {
    const a = this.currentAttacker()
    const skills = this.replaySkillsSegment()
    const prefix =
      `L${this.cfg.level.id}` +
      `|A${a.attack}.${a.critPermille}.${a.critMultiplierPermille}` +
      `.${a.reactionMultPermille}.${a.elementCap}.${a.reactionTier}.${a.elementCoefPermille}` +
      `|S${skills}` +
      // 复活的额外血量。它是唯一能撑血又不属于关卡的量，
      // 不进 prefix 就能改本地这一行白扛无数次漏怪（服务端只存 hash、不重算）。
      //
      // 未复活时写 `|X0` 而不是省略整段：省略会让「有前缀」与「无前缀」
      // 两种 prefix 长度不同，将来再加字段时容易把两者混淆。
      `|X${this.cfg.extraBaseHp ?? 0n}`

    // 事件序列编码成紧凑文本，保证跨端一致
    const parts: string[] = [prefix]
    for (const e of this.replay) {
      parts.push(`${e.t}|${e.type}|${e.a}|${e.b}|${e.c}`)
    }
    return hex16(fnv1a64(parts.join(';')))
  }

  get replayEventCount(): number {
    return this.replay.length
  }

  // ---------- 波次 ----------

  private beginWave(index: number): void {
    this.waveIndex = index
    this.phase = 'wave'
    this.deck.newWave()
    this.deck.discardsLeft += this.buffs.freeDiscard

    const wave = this.cfg.level.waves[index]
    if (!wave) {
      // ⚠️ 空关卡不是胜利。
      // 原先这里是 finish(true)：waves=[] 的关卡 start() 立刻判胜，
      // 而服务端 MaxKillsFor(gl)=0 让 `kills(0) >= 0` 成立，照样发掉落。
      // 畸形关卡因此变成"秒胜 + 发钱"。
      // 当前 levelgen 必填 >=5 波，所以不可达；但 level 是网络数据，
      // 缺失字段时这个分支正是入口。
      this.finish(false)
      return
    }
    this.spawnQueue = []
    for (const group of wave.spawns) {
      // ⚠️ delay/interval 的单位是**毫秒**（levelgen.go 生成时按 ms，
      // 字段注释也写明「毫秒」），而 atTick 是 tick 数（每 tick 50ms）。
      // 直接相加等于把整关节奏放慢 50 倍：
      // 实测第 1 关第一波 delay=1012ms 被当成 1012 tick = 50.6 秒才出第一只怪，
      // 全关 39 只怪要刷 18.7 分钟，期间玩家在空场干等。
      //
      // 这里统一折算成 tick，并向上取整 —— 向上取整保证
      // 「间隔 N 毫秒」不会因为截断变成「间隔 0 毫秒」而让同组怪同时出现。
      // 第 158 轮：两组节奏乘以 tuning 倍率。
      //
      // ⚠️ `Math.max(1, ...)` 保住的正是原来的那条不变量：
      // 「间隔 N 毫秒」不能因为截断变成「间隔 0 毫秒」而让同组怪同时冒出来。
      // 缩放只会把结果往 0 推得更近，所以这个下限必须跟着缩放一起加。
      const t = this.tuning
      const delayTicks = Math.max(1, Math.ceil((group.delay * t.waveDelayPermille) / 1000 / TICK_MS))
      const intervalTicks = Math.max(1, Math.ceil((group.interval * t.waveIntervalPermille) / 1000 / TICK_MS))
      for (let i = 0; i < group.count; i++) {
        this.spawnQueue.push({
          enemyId: group.enemy_id,
          atTick: this.tick + delayTicks + i * intervalTicks,
          uid: this.uidSeq++,
        })
      }
    }
    // 确定性洗牌：同一波内的出场顺序由 PRNG 决定
    for (let i = this.spawnQueue.length - 1; i > 0; i--) {
      const j = this.rng.intn(i + 1)
      const tmp = this.spawnQueue[i]
      this.spawnQueue[i] = this.spawnQueue[j]
      this.spawnQueue[j] = tmp
    }

    this.emit({ type: 'wave_start', index })
    this.record(this.tick, 'wave', index)
  }

  /**
   * 远程敌人攻击间隔（毫秒）→ 按 tuning 缩放后的整数毫秒。
   *
   * 抽成一处是为了让 `attackInterval`（基准，用于重置）与
   * `attackCooldown`（当前剩余）**必然同源**：
   * 它们在自适应里被改写是两个不同的量，却必须从同一个换算出。
   */
  private scaledAttackInterval(intervalMs: number): number {
    return Math.max(1, Math.round((intervalMs * this.tuning.enemyAttackIntervalPermille) / 1000))
  }

  private spawnEnemy(enemyId: number, uid: number): void {
    const def = this.cfg.enemies.get(enemyId)
    if (!def) return
    const resist = new Map<Element, bigint>()
    for (const e of ELEMENT_ORDER) {
      // 字段名与服务端 json tag 对齐（snake_case）
      const v = def.resist?.[e] ?? 0
      resist.set(e, clampInt64(BigInt(v), -MAX_RESIST, MAX_RESIST))
    }
    // 两个**出生即恒定**的派生量，在此一次性算好（第 158 轮性能整改）：
    // 它们在tick 内循环里被调用的次数是全引擎最多的，逐次重算等于把同一个
    // 值反复转换上千遍，且每次都新建一个 bigint。详见 types.ts 的字段注释。
    const attackRangeFixed = toFixed(def.attack_range)
    const hitRadiusFixed = toFixed(28 + def.fly_height * 0.1)
    const hitRadius2 = hitRadiusFixed * hitRadiusFixed
    const e: Enemy = {
      uid,
      defId: enemyId,
      name: def.name,
      category: def.category,
      x: toFixed(FIELD_W - 40),
      y: toFixed(600 + this.rng.intn(340)),
      hp: BigInt(def.hp),
      maxHp: BigInt(def.hp),
      shield: BigInt(def.shield_hp),
      // ⚠️ 这里**只能**是敌人自身的护甲，不能加 buffs.armorPermille。
      //
      // buffs.armorPermille 来自卡牌「加固工事：防线护甲 +10%」，
      // 玩家预期是**减少漏怪时的伤害**。但它曾被加到敌人的护甲上，
      // 于是效果完全反向：一张写着"防线护甲"的卡让玩家变弱 ——
      // 玩家所有伤害打敌人时先被减 10%，而漏怪伤害一分不减免。
      //
      // 正确的消费点是漏怪结算的两处 applyArmor（见 updateEnemies），
      // 那里用的才是 this.baseArmorPermille。
      armorPermille: BigInt(def.armor || 0),
      flyHeight: def.fly_height,
      burrow: def.burrow,
      isBoss: def.is_boss,
      resist,
      stacks: new Map(),
      applyElement: (el: Element, add: bigint, cap: bigint) => {
        const cur = e.stacks.get(el) ?? 0n
        const next = cur + add > cap ? cap : cur + add
        if (next !== cur) e.stacks.set(el, next)
      },
      speed: BigInt(def.speed),
      attack: BigInt(def.attack),
      attackRange: BigInt(def.attack_range),
      // ⚠️ 上面那个 `attackRange` 是**逻辑单位**的 bigint（内容就是
      // `def.attack_range`），而 updateEnemies 的射程比较发生在定点坐标系
      // （`dist = e.x - BASE_X_FIXED`）。两种量纲并存不是笔误，
      // 但每次要用就得 `toFixed(Number(attackRange))` 走一趟
      // bigint → number → bigint 的往返。出生时算一次即可。
      attackRangeFixed,
      // 单体命中半径平方（派生缓存，必须与 flyHeight 一致 —— 见 types.ts）
      hitRadius2,
      attackInterval: Math.max(1, Math.round((def.attack_interval * this.tuning.enemyAttackIntervalPermille) / 1000)),
      attackCooldown: this.scaledAttackInterval(def.attack_interval),
      frozenMs: 0,
      stunnedMs: 0,
      slowedMs: 0,
      amplifyPermille: 0n,
      knockback: 0n,
      armorShredMs: 0,
      armorShredPermille: 0n,
      dead: false,
      spawnProgress: 0,
      hitFlashMs: 0,
    }
    this.enemies.push(e)
  }

  /**
   * 推进敌人位置。抽出来是为了让引擎内部调用与测试调用走同一份逻辑 ——
   * 之前 updateEnemies 在 tick 开头就做了位移，导致测试无法单独验证。
   */
  stepEnemyMotion(e: Enemy, frozenAll: boolean): void {
    // `e.dead` 守卫的 true 分支**不可达**：唯一调用点 updateEnemies 在循环里
    // 已先 `if (e.dead) continue`（见上方 updateEnemies），传进来的 e 必非 dead。
    // 保留是防御未来新增调用点，当前无法触达。
    /* v8 ignore next -- 见上：调用点已过滤 dead，此守卫真分支不可达 */
    if (e.dead) return
    if (e.spawnProgress < SPAWN_PROGRESS_FULL) {
      e.spawnProgress = Math.min(SPAWN_PROGRESS_FULL, e.spawnProgress + this.tuning.spawnProgressStep)
      return
    }
    if (e.hitFlashMs > 0) e.hitFlashMs -= TICK_MS
    if (e.frozenMs > 0) e.frozenMs -= TICK_MS
    if (e.stunnedMs > 0) e.stunnedMs -= TICK_MS
    if (e.slowedMs > 0) e.slowedMs -= TICK_MS
    if (e.armorShredMs > 0) e.armorShredMs -= TICK_MS

    const frozen = e.frozenMs > 0 || e.stunnedMs > 0 || frozenAll
    if (frozen) return

    if (e.knockback !== 0n) {
      e.x += e.knockback
      e.knockback = 0n
    } else {
      const slowFactor = e.slowedMs > 0 ? 500n : 1000n
      // 第 158 轮：整体推进速度倍率（`tuning.enemySpeedPermille`）。
      // 它只作用于位置推进，不参与任何伤害结算 ——
      // 倍率是「多快走完这段路」，不是「走多少」。
      const rate = BigInt(this.tuning.enemySpeedPermille)
      const step = mulDiv(mulDiv(e.speed, slowFactor, 1000n), rate, 1000n) * TICK_BIG / 1000n
      e.x -= step
    }
  }

  // ---------- 主循环 ----------

  /** 推进一个固定步长。返回本步产生的事件 */
  step(): BattleEvent[] {
    if (this.phase === 'won' || this.phase === 'lost') return this.drainEvents()

    // ⚠️ 第 159 轮：选牌阶段**冻结战斗时钟**（I-6 根修）。
    //
    // 原实现里 tick / elapsedMs 每次 step 无条件自增，包括玩家在
    // 选牌界面思考的每一格。而事件 tick 是 replayHash 的输入 ——
    // 于是「真实玩家的时间线」与「零等待重放的时间线」必然错开，
    // 哪怕只犹豫 50ms。线上两笔真实结算 100% 被拒（10-16 起）即源于此。
    //
    // 冻结后决策在战斗时间里**不耗时**：
    //   - 交互模式：点击发生在两次 step 之间，此时 tick 恒为 T；
    //     take/skip 立刻完成本波（beginWave 也落在 T）。
    //   - 重放模式：applyReplayDecision 在本函数内、tick++ 之前执行，
    //     决策事件同样全部落在 T。
    // 两条路径的事件序列与 tick 严格一致，与玩家思考多久无关。
    if (this.phase === 'card_select') {
      if (this.replayScript !== null) this.applyReplayDecision()
      // 决策把本波推进到下一波了则继续（tick++ 后立即开始战斗）；
      // 仍是 card_select（交互模式等待玩家点击）则本 step 到此为止。
      if (this.phase === 'card_select') return this.drainEvents()
    }

    this.tick++
    this.elapsedMs += TICK_MS

    // 停滞兜底：放在 tick++ 之后、任何战斗逻辑之前。
    // 位置很关键 —— 必须在 phase 检查之后（本函数开头已 return 掉终局），
    // 且必须在移动/开火之前，这样"到上限"这件事本身是这次 tick 的第一个事实。
    if (this.checkStalemate()) return this.drainEvents()

    this.heat.update(TICK_MS)
    this.heat.tickCooldown(TICK_MS, this.skills)

    if (this.phase === 'wave') {
      this.updateSpawns()
      this.updateEnemies()
      this.updateAutoFire()
      this.updateProjectiles()
      this.updateTerrain()
      this.updateBurnClouds()
      this.updateFloats()
      this.checkWaveEnd()
    }

    this.heatMax = Number(this.heat.maxHeatThisBattle)

    return this.drainEvents()
  }

  private updateSpawns(): void {
    //
    // ⚠️ 第 158 轮：「倒序出场 + 顺序压缩」两步走。顺序不能改。
    //
    // 原实现是 `splice(i, 1)` 逐个剔除 —— 每次 splice 都是 O(n) 的元素搬移。
    // 改成压缩后仍需保持两个性质：
    //  1. **spawn 顺序必须是「从尾到头」** —— 原循环是 `i--`，
    //     所以 spawnEnemy 的出场次序依赖于数组的下标顺序；
    //     而 spawnEnemy 内部会消耗 `rng.intn` 生成 y 坐标，
    //     **出场顺序变了 y 坐标分配就变了 → 敌人位置变了 → 命中判定变了
    //     → replayHash 失配**。所以本步必须继续倒序遍历。
    //  2. 剩余元素保持相对顺序（等下一 tick 再倒 i--，语义才一致）。
    const q = this.spawnQueue
    for (let i = q.length - 1; i >= 0; i--) {
      if (q[i].atTick <= this.tick) {
        this.spawnEnemy(q[i].enemyId, q[i].uid)
      }
    }
    compactInPlace(q, (s) => s.atTick > this.tick)
  }

  private updateEnemies(): void {
    const frozenAll = this.heat.overheated
    for (const e of this.enemies) {
      if (e.dead) continue
      this.stepEnemyMotion(e, frozenAll)

      // 远程敌人攻击
      //
      // ⚠️ `e.x > BASE_X` 这个条件是必需的，不是优化。
      // 下面的「抵达防线」分支已经在处理 e.x <= BASE_X 的敌人。
      // 曾经两个 if 顺序执行、没有互斥：敌人越过防线后
      // `dist = e.x - BASE_X` 变成负数，`<= attackRange` 必然成立，
      // 于是同一个 tick 里既远程打一次、又按抵达扣一次 ——
      // 双倍伤害、leaked 计 2、发出两条 leak 事件。
      // 内容表里远程敌人（attack_range 150~600）大量存在，
      // 每个抵达时都触发一次，防线血量被额外扣掉接近一倍。
      if (!e.burrow && e.attack > 0n && e.attackRange > 0n && e.x > BASE_X_FIXED) {
        e.attackCooldown -= TICK_MS
        if (e.attackCooldown <= 0) {
          e.attackCooldown = e.attackInterval
          const dist = e.x - BASE_X_FIXED
          if (dist <= e.attackRangeFixed) {
            const dmg = this.leakDamageFor(e)
            this.baseHp -= dmg
            this.leaked++
            this.emit({ type: 'leak', damage: dmg })
            // ⚠️ 第 70 轮：`a` 从 `uidOf(dmg)` 改成 `e.uid`。
            //
            // 两条漏怪路径此前**语义不一致**：
            //   射程内扣血  →  `record(tick, 'leak', uidOf(dmg))`
            //   抵达防线    →  `record(tick, 'leak', e.uid)`
            //
            // `uidOf(v) = Number(v % 100000n)` —— 传进去的是**伤害值**，
            // 于是 `a` 变成了「漏怪伤害 mod 100000」，与任何 uid 无关。
            //
            // 判定它是接线错误而非约定的证据：`uidOf` 全仓**只有一个调用点**，
            // 函数名说「取 uid」而实参是伤害值 —— 名字与实参对不上，
            // 说明写的时候想的是别的东西。
            //
            // 后果：
            //  1. **语义错位** —— 这条事件不记录是哪只怪漏的，
            //     事后无法从回放定位责任目标
            //  2. **信息损失** —— 伤害相差 100000 的两次漏怪在哈希里
            //     不可区分（`leakDamageFor` 的量级是
            //     `baseHpMax × attack / 3600`，当前几百到几千，
            //     尚未跨过 10^5，但随 base_hp 增长会跨过）
            //
            // 现在 `a` 统一是敌人 uid，伤害值放进 `b`
            // —— `b` 此前在 leak 事件上恒为 0，没被别的类型占用。
            this.record(this.tick, 'leak', e.uid, Number(dmg))
            if (this.baseHp <= 0n) {
              this.baseHp = 0n
              this.finish(false)
              return
            }
          }
        }
      }

      // 抵达防线（`BASE_X_FIXED` 取代了原先每敌每 tick 的 `toFixed(BASE_X)`）
      if (e.x <= BASE_X_FIXED) {
        e.dead = true
        const dmg = this.leakDamage(e)
        this.baseHp -= dmg
        this.leaked++
        this.emit({ type: 'leak', damage: dmg })
        // ⚠️ 第 70 轮：`b` 补上伤害值，与射程内那条对齐。
        //
        // 两条路径此前一处写 uid 一处写伤害，且都没有记录另一项 ——
        // 也就是说无论走哪条路，都**丢掉了**一个信息。
        // 现在约定：`a` = 敌人 uid，`b` = 漏掉的伤害值。
        this.record(this.tick, 'leak', e.uid, Number(dmg))
        if (this.baseHp <= 0n) {
          this.baseHp = 0n
          this.finish(false)
          return
        }
      }
    }
    // 剔除本 tick 标记为 dead 的敌人。
    //
    // ⚠️ 保留相对顺序，不能用 swap-remove —— 顺序进 checkProjectileHit 的
    // 遍历顺序，进而决定同帧多命中时的结算先后，会改变事件流与 replayHash。
    compactInPlace(this.enemies, (x) => !x.dead)
  }

  /**
   * 自动索敌开火：玩家只做微调，不做逐发操作。
   *
   * 热量检查放在索敌**之后**：先确认有目标再扣热量，
   * 否则一波末尾敌人还没刷完就会白白积热并过热，
   * 玩家会看到"我没出手却过热了"这种无法理解的死法。
   */
  private updateAutoFire(): void {
    if (this.heat.overheated) return

    // ⚠️ 死区兜底：必须在遍历技能**之前**做一次。
    //
    // 死区怎么形成的：tryCast 允许热量正好到 cap（`heat + cost > cap` 才拒），
    // 而 checkOverheat 要求 heat >= cap。于是当
    //   cap - 最便宜技能热量 < heat < cap
    // 时，没有任何技能能放（都超 cap），可 checkOverheat 又不触发（没到 cap）。
    // heat 停在这个区间里出不来，战斗永久停摆。
    //
    // 实测后果（第 1 关、4 个技能 20/18/22/20 热量、seed 12345）：
    // 385 秒只开出 5 发、0 杀 10 漏、0 星 —— 游戏完全不可玩。
    //
    // 修法：进自动循环前，若「任何技能都放不出」就强制走一次过热。
    // 语义上也说得通 —— 热量已经高到连最便宜的技能都用不起了，
    // 这在 I-2 的框架里就是「过热」，玩家的正确反应本就是停手。
    //
    // 注意必须在 `pickTarget` 之前：无目标的空场里推进热量到死区
    // 同样需要能被过热解救，否则玩家在等刷怪时也会卡死。
    if (this.heatStuck()) {
      this.enterOverheat()
      return
    }

    for (const s of this.skills) {
      if (s.slot >= this.activeSlots) continue // 被动槽不主动释放
      if (s.cooldownRemaining > 0) continue
      if (this.heat.heat + s.heatCost > this.heat.cap) continue

      const target = this.pickTarget(s)
      if (!target) continue

      // tryCast 失败的分支**不可达**：上面第 725 行已 `if (heat + heatCost > cap) continue`
      // 预过滤，其判据与 tryCast 内部拒绝条件（heat+cost>cap）逐字相同，且两行之间
      // pickTarget 不改热量。故走到这里 tryCast 必然成功（并原子地累加热量）。
      // 保留 tryCast 的返回值检查是"预检 + 原子提交"的双保险，但当前 continue 无法触达。
      /* v8 ignore next -- 见上：725 行已预过滤同一判据，tryCast 必成功，此 continue 不可达 */
      if (!this.heat.tryCast(s.heatCost)) continue
      s.cooldownRemaining = s.cooldownMs
      this.fire(s, target)

      // ⚠️ 必须在开火后检查过热 —— 热量打满的那一刻正是"用尽最后一点资源"的时刻。
      // 若在开火前检查，玩家会看到"我还没出手就过热了"。
      //
      // 这个调用一旦漏掉，热量会永久卡在上限、再也放不出技能（衰减虽在，
      // 但不会触发过热状态），战斗直接停摆 —— 属于静默失效。
      if (this.heat.checkOverheat()) {
        this.enterOverheat(this.skillIndexOf(s))
        break // 一次性触发，避免同帧多个技能重复发事件
      }
    }
  }

  /**
   * 进入过热状态。
   *
   * 这里是「隔热护罩」（overheat_guard 机制卡）的**唯一**消费点。
   *
   * ⚠️ 该卡此前只写不读：`buffs.overheatGuard += m.value` 之后再无任何读取点，
   * 所以玩家拿到一张写着「过热时免疫一次过热」的卡，
   * 观察不到任何变化 —— 但它会通过 mechanicIndex 参与 replayHash，
   * 也就是说**哈希记录了一个不产生任何效果的选择**。
   *
   * 5 张机制卡里 pierce_bonus / chain_bonus / aoe_bonus / free_discard
   * 都有真实消费点，只有这一张是空转。
   *
   * 触发时：消耗一层护盾、**不进入过热**、且不弹 overheat 事件
   * （没真的过热，弹事件会让 UI 显示"过热"而实际没过热）。
   */
  private enterOverheat(skillIndex = -1): void {
    if (this.buffs.overheatGuard > 0) {
      this.buffs.overheatGuard--
      // 护盾生效：清空热量当作"扛过去了"，但不进入过热状态。
      // 清空是必须的 —— 否则热量仍停在死区里，下一 tick 又会触发兜底，
      // 形成"每 tick 消耗一层护盾"的空转。
      this.heat.absorbOverheat()
      this.emit({ type: 'card_heated' })
      this.record(this.tick, 'guard', 0)
      return
    }
    this.heat.forceOverheat()
    this.emit({ type: 'overheat' })
    this.record(this.tick, 'overheat', skillIndex)
  }

  /**
   * 漏进防线一只敌人造成的伤害。
   *
   * ⚠️ 这里曾经是 `e.attack > 0 ? e.attack : applyArmor(e.maxHp, ...)`，
   * 也就是**拿敌人的血量当漏怪伤害**。后果不是"数值偏大"，而是：
   *
   *   血量 ×8  →  漏怪伤害 560~2080  →  base_hp(1000) 漏一只就归零
   *   血量 ×16 →  漏一只必死
   *
   * 于是平衡空间被压成一条极窄的缝：血量低到玩家能全清时，
   * 分数被击杀分锁死、所有成长维度收益为 0；血量一高就变成
   * "漏一只即败"，成长维度同样没有空间（只剩"从失败到成功"的跳变）。
   * 实测 (弹速, 血量) 网格里 18 个组合没有一个落在健康区间。
   *
   * 正确的语义：漏怪的代价由**推进本身**决定，而不是由这只怪有多硬决定。
   * 有攻击力的敌人按攻击力算；无攻击力的杂兵给一个固定的推进伤害 ——
   * 大致是"漏掉它相当于丢掉 base_hp 的一个固定比例"，
   * 于是「漏得多」是渐进惩罚（可调优的难度曲线），
   * 而不是「血量一改就变成一击必杀」的悬崖。
   */
  private leakDamage(e: Enemy): bigint {
    return this.leakDamageFor(e)
  }

  /**
   * 一次漏怪对防线造成的伤害（已计护甲）。
   *
   * 「射程内扣血」与「抵达扣血」**必须用同一个函数** ——
   * 两处各写一份公式时，护甲的效果会被两条路径分摊，
   * 而 leaked 又把两类混在一起计数，于是任何按关卡平均的测量都不可信
   * （第 50 轮就栽在这里：把 19 次漏怪按关卡平均分类，得出过错的归因）。
   *
   * - 有攻击力：底血 × attack / LeakAttackerDivisor
   * - 无攻击力：底血 / LeakDamageDivisor（杂兵兜底，原本就有）
   */
  private leakDamageFor(e: Enemy): bigint {
    if (e.attack <= 0n) return applyArmor(this.breachDamage, this.defenseArmorPermille())
    // 先乘后除，避免整数截断把小数吃掉
    const scaled = (this.baseHpMax * e.attack) / LeakAttackerDivisor
    return applyArmor(scaled, this.defenseArmorPermille())
  }

  /**
   * 防线的有效护甲 = 关卡基础护甲 + 卡牌加成 + **攻方护甲加成**。
   *
   * ⚠️ 卡牌加成（buffs.armorPermille）只在这里生效。
   * 它曾经被加到 `spawnEnemy` 里敌人的护甲上，效果完全反向 ——
   * 写着「防线护甲 +10%」的卡让玩家变弱。
   *
   * 攻方护甲（attacker.armorPermille）是本轮补上的第三项：
   * 装备的 `BaseArmor`、专精树的 armor 节点、宝石的 gem_armor 词条
   * 全部汇总到这一个字段。此前它们**只进 I-7 构筑评分**，
   * 战斗里完全无效 —— 玩家穿上「钢鳞胸甲」后漏怪伤害一点没少。
   *
   * applyArmor 内部已有 MAX_ARMOR=750‰ 封顶，
   * 所以「关卡 250‰ + 卡 600‰ + 装备 250‰」会收敛到 750‰，那是设计内的 clamp。
   */
  private defenseArmorPermille(): bigint {
    return this.baseArmorPermille + this.buffs.armorPermille + this.cfg.attacker.armorPermille
  }

  /**
   * 是否已陷入「放不出任何技能」的死区。
   *
   * 判据：存在至少一个已装备的主动技能（否则不算被困），
   * 且它的热量需求放不进当前剩余额度。
   * 冷却中的技能不参与判据 —— 冷却会自己结束，不构成永久困住。
   */
  private heatStuck(): boolean {
    const costs: bigint[] = []
    for (const s of this.skills) {
      if (s.slot >= this.activeSlots) continue // 被动槽不消耗热量，不参与判据
      costs.push(s.heatCost)
    }
    return this.heat.isStuckFor(costs)
  }

  /** 在技能列表里找下标，找不到返回 -1（仅用于事件记录） */
  private skillIndexOf(s: EquippedSkill): number {
    return this.skills.findIndex((x) => x.skillId === s.skillId)
  }

  /** 索敌优先级：BOSS/精英 > 最近目标；优先能命中的（溅射/穿透/高伤） */
  private pickTarget(s: EquippedSkill): Enemy | null {
    //
    // ⚠️ 第 158 轮：改成单趟扫描。
    //
    // 改前这里每个技能每 tick 都 `filter` 出两个临时数组（live、evasive）
    // 再各跑一次 `reduce` —— 4 个技能 × 20Hz = 每秒 160 个临时数组，
    // 4 个技能 × 20Hz = 每秒 160 个临时数组，而同一个 e 每次都要被
    // 走两遍（先判是否 live、再看是否 evasive）。
    //
    // **必须保持的语义**（否则事件流会变、replayHash 会失配）：
    //   - `reduce((a, b) => (a.x <= b.x ? a : b))` 取的是**最靠前的、
    //     并列时第一个** —— <= 让它保留先出现者。下面的两次扫描
    //     用同样的 `<`（严格小于才替换）来复刻这个 tie-break。
    //   - evasive 与否的分支条件、优先级不变。
    const evasiveCapable = s.aoeRadius > 0 || s.pierce > 0
    let target: Enemy | null = null
    let evasive: Enemy | null = null
    for (const e of this.enemies) {
      if (e.dead || e.spawnProgress < SPAWN_PROGRESS_FULL) continue
      if (target === null || e.x < target.x) target = e
      if (evasiveCapable && (e.flyHeight > 0 || e.burrow)) {
        if (evasive === null || e.x < evasive.x) evasive = e
      }
    }
    if (evasive !== null) return evasive
    return target
  }

  private fire(s: EquippedSkill, target: Enemy): void {
    this.shots++
    // 第 158 轮：纯飞行表现倍率 —— 不影响任何伤害结算，只压缩
    // 「出膛到命中」之间那段玩家无法干预的等待。
    const base = s.projectileSpeed || 60000
    const speed = (BigInt(base) * BigInt(this.tuning.projectileSpeedPermille)) / 1000n
    const dx = target.x - toFixed(BASE_X)
    const dy = target.y - BASE_Y_FIXED
    const len = maxBig(1n, sqrtApprox(dx * dx + dy * dy))
    // 归一化方向（定点，保持确定性）
    const nx = (dx * speed) / len
    const ny = (dy * speed) / len

    this.projectiles.push({
      uid: this.uidSeq++,
      skillId: s.skillId,
      element: s.element,
      x: toFixed(BASE_X),
      y: BASE_Y_FIXED,
      vx: nx,
      vy: ny,
      damage: s.baseDamage,
      applyStacks: s.applyStacks,
      pierceLeft: s.pierce + this.buffs.pierceBonus,
      chainLeft: s.chain + this.buffs.chainBonus,
      hitSet: new Set(),
      hitCounted: false,
      aoeRadius: s.aoeRadius + this.buffs.aoeBonus,
      dead: false,
      trailLen: 0,
      slot: s.slot,
    })
    this.emit({ type: 'fire', slot: s.slot, skillId: s.skillId })
    this.record(this.tick, 'fire', s.skillId, s.slot)
  }

  private updateProjectiles(): void {
    // 每 tick 分若干等分子步进，降低高速弹丸穿透漏判
    const SUB_STEPS = 2
    const tickBig = TICK_BIG

    // ⚠️ 第 158 轮：把「哪些地形当前挡弹」与它们的**定点坐标**在 tick 开头
    // 算好。改前这两件事都在 `弹丸 × 子步进` 的内层循环里做：
    //   - `t.blocksProjectile()`：状态在 tick 内不变（updateTerrain 在之后才跑），
    //     却对每个弹丸每个子步重复调用
    //   - `toFixed(t.x) / toFixed(t.y)`：每次调用新建一个 bigint
    // 摊到每 tick 一次后，内层循环只剩几何比较。
    const blockers = this.blockersFx
    blockers.length = 0
    for (const t of this.terrains) {
      if (t.blocksProjectile()) {
        blockers.push({ terrain: t, cx: toFixed(t.x), cy: toFixed(t.y) })
      }
    }

    for (const p of this.projectiles) {
      // `p.dead` 守卫的 true 分支**不可达**：每次 updateProjectiles 末尾都剔除
      // 了 dead 弹丸（见函数尾），故下一 tick 进入本循环时数组里不含 dead。
      /* v8 ignore next -- 见上：末尾已滤除 dead，此守卫真分支不可达 */
      if (p.dead) continue
      for (let s = 0; s < SUB_STEPS; s++) {
        p.x += p.vx / tickBig
        p.y += p.vy / tickBig
        p.trailLen = p.trailLen + 1

        // 越界（用预算好的定点边界，取代原先每子步两次的 toFixed）
        if (p.x < 0n || p.x > FIELD_W_FIXED || p.y < 0n || p.y > FIELD_H_FIXED) {
          p.dead = true
          break
        }
        // 被崩塌前的掩体阻挡。
        //
        // ⚠️ 这里**必须把弹丸的伤害喂给掩体**，否则掩体永远打不破。
        //
        // 曾经的写法只是 `p.dead = true; break`，于是：
        //
        //   掩体挡住弹丸 → 弹丸销毁 → 走不到 checkProjectileHit
        //   → 掩体唯一的充能源（onHit，只在弹丸命中**敌人**时调用）永不触发
        //   → 掩体永不崩塌 → 弹丸继续被挡          ← 循环依赖
        //
        // 实测后果：第 22/33/34 关**永远打不完**。弹丸轨迹实测显示，
        // 从 (60,880) 射向 (884,638) 的弹丸在 (497,752) 消失，
        // 而那里距掩体 (514,654) 恰好 99.5 < 100 —— 被挡。
        // 命中率掉到 1%，12000 tick 只杀 3 只怪，引擎永久停在 wave 阶段。
        //
        // 而 `onHit` 的元素门槛又让情况更糟：掩体只吃动能，
        // 默认构筑是 fire/fire/fire/ice，**一个动能都没有**。
        //
        // 现在弹丸打在掩体上等同于打在敌人身上（有伤害、有元素），
        // 于是"用动能砸开掩体、打开弹道"这个原本的设计意图才真正成立。
        for (const b of blockers) {
          if (this.withinTerrainFx(b.cx, b.cy, p.x, p.y)) {
            const t = b.terrain
            if (t.onHit(p.element, p.damage, p.x, p.y)) {
              this.terrainUsed.push(t.kind)
              this.emit({ type: 'terrain', kind: t.kind, x: t.x, y: t.y })
              this.record(this.tick, 'terrain', terrainIndex(t.kind), t.x, t.y)
            }
            p.dead = true
            break
          }
        }
        if (p.dead) break

        this.checkProjectileHit(p)
        if (p.dead) break
      }
    }
    compactInPlace(this.projectiles, (p) => !p.dead)
  }

  private checkProjectileHit(p: Projectile): void {
    for (const e of this.enemies) {
      if (e.dead || e.spawnProgress < SPAWN_PROGRESS_FULL) continue
      if (p.hitSet.has(e.uid)) continue
      if (!this.hitEnemy(p, e)) continue

      // 穿透弹丸一发可命中多只敌人；hits 口径是「有多少次开火命中了东西」，
      // 所以只在首次主目标命中记一次，后续穿透 / 溅射 / 弹射都不再记。
      // 旧实现每个被穿透的敌人都 hits++，高穿透局稳定产出 hits > shots，
      // 服务端 ValidateSettle 以 ErrInvalidHitRate 拒掉合法战绩。
      if (!p.hitCounted) {
        this.hits++
        p.hitCounted = true
      }
      p.hitSet.add(e.uid)

      // 溅射
      //
      // `this.hits` 只在**首次主目标**命中时自增一次，applyAoe / 弹射 / 后续穿透都不加。
      //
      // hits 的语义是「有多少次开火命中了东西」，不是「总共造成了几次伤害结算」。
      // 理由是一条跨端强约束：服务端 ValidateSettle 拒 in.Hits > in.Shots
      // （ErrInvalidHitRate），engine.test.ts 也有 hits <= shots。
      // 一发带 aoe/chain 的弹丸本就能命中多个敌人，每次结算都 hits++ 会让
      // 高 chain + 高 pierce 的构筑稳定产出 hits > shots —— 那是真的 422。
      if (p.aoeRadius > 0) {
        this.applyAoe(p, e, p.aoeRadius)
      }
      // 弹射
      if (p.chainLeft > 0) {
        // 第 158 轮：同样改成单趟最近邻扫描， replace filter + reduce 的
        // 两次全量遍历。tie-break 与原写法一致（`d1 < d2 ? x : best` → 严格更小才替换，
        // 并列时保留先出现者），所以选中的目标与原实现**逐位相同**。
        let next: Enemy | null = null
        let bestD = 0n
        for (const x of this.enemies) {
          if (x.dead || p.hitSet.has(x.uid)) continue
          const d = dist2(p.x, p.y, x.x, x.y)
          if (next === null || d < bestD) {
            next = x
            bestD = d
          }
        }
        if (next) {
          p.chainLeft--
          p.x = next.x
          p.y = next.y
          // 弹射目标必须**当场结算伤害**（第 65 轮修复）。
          //
          // 原来是 `p.hitSet.add(next.uid); continue`：
          // continue 只是数组游标前进，不会回头结算 next；
          // 而 next 已被写进 hitSet，下一轮开头的 hitSet.has 会跳过它。
          // 于是弹射只消耗 chainLeft、只位移弹丸，目标一点伤害都吃不到 ——
          // 连锁闪电 / 电弧弹这一整类多目标技能的定位完全失效。
          //
          // 结算顺序：先结算、后写 hitSet（反过来会重复结算）。
          if (this.hitEnemy(p, next, true)) {
            p.hitSet.add(next.uid)
          }
          continue
        }
      }
      // 穿透
      if (p.pierceLeft > 0) {
        p.pierceLeft--
        continue
      }
      p.dead = true
      return
    }
  }

  /**
   * 对单个敌人结算一次命中。
   *
   * skipRadius 用于**已经确定要命中**的路径：溅射（applyAoe 已按 aoe_radius
   * 选好目标）与弹射（弹丸直接跳到目标身上，距离恒为 0）。
   *
   * 为什么必须显式跳过（第 65 轮）：原实现无条件执行 withinEnemy，
   * 而 withinEnemy 的半径是 toFixed(28 + flyHeight*0.1) —— 那是**单体命中半径**，
   * 不是溅射半径。于是 applyAoe 按 aoeRadius 正确选出的目标，紧接着被这 28
   * 单位再裁一次：声明的 aoe_radius 被当成 28，所有溅射技能实质失效
   * （只有彼此贴在一起、距命中点不到 28 单位的敌人才会被顺带打到）。
   */
  private hitEnemy(p: Projectile, e: Enemy, skipRadius = false): boolean {
    if (!skipRadius && !this.withinEnemy(e, p.x, p.y)) return false

    // 把敌人的运行时状态包成 Defender，复用与 Go 完全一致的结算。
    // 削甲生效期（armor_break）内折进有效护甲：削到 0 为止，不为负。
    const effArmor =
      e.armorShredMs > 0
        ? (e.armorPermille > e.armorShredPermille
            ? e.armorPermille - e.armorShredPermille
            : 0n)
        : e.armorPermille
    const def = new Defender(e.hp, e.shield, effArmor)
    for (const [el, v] of e.resist) def.resist.set(el, v)
    for (const [el, v] of e.stacks) def.stacks.set(el, v)
    // 受击伤害放大（超导/急速冻结）
    if (e.amplifyPermille > 0n) {
      for (const el of ELEMENT_ORDER) {
        const cur = def.resistOf(el)
        def.resist.set(el, cur - e.amplifyPermille / 10n)
      }
    }

    const att = this.currentAttacker()
    const input = {
      skillDamage: p.damage,
      skillElement: p.element,
      applyStacks: p.applyStacks,
      roll: this.rng.roll(),
    }
    // R9：在 applyElementStacks 之前取「旧元素」，否则会把本次弹丸也算进去。
    // 只用于 reaction 事件的展示字段，不参与命中/伤害/回放哈希。
    const existingElement = def.dominantElement()
    const res: HitResult = resolveHit(att, def, input)
    // 施加元素必须在伤害结算之后，否则会自我触发反应
    applyElementStacks(att, def, input)

    // 写回敌人状态
    e.hp = def.hp
    e.shield = def.shield
    e.stacks = def.stacks
    e.hitFlashMs = this.tuning.hitFlashMs
    if (res.dispelShield && e.shield === 0n) {
      this.pushFloat(e.x, e.y, '护盾驱散', '#58a6ff', 14)
    }
    //
    // ⚠️ 第 88 轮：`amplifyPct` 与 `statusDurationMs` 是**两件独立的事**，
    // 原来被一个 `if res.statusDurationMs > 0` 捆在一起。
    //
    // # 缺陷：潜伏耦合 —— 加一条「只有增伤、没有状态」的反应会静默失效
    //
    // 原写法：
    //
    //    if (res.statusDurationMs > 0) {
    //      const spec = REACTIONS[...]
    //      if (spec.amplifyPct > 0) e.amplifyPermille = ...
    //      ...frozenMs / stunnedMs...
    //    }
    //
    // `amplifyPct` 的生效被 `statusDurationMs > 0` 把门，于是：
    //
    //	新增一条 amplify_pct = 300、status_duration_ms = 0 的反应
    //	→ 受击增伤**永远不会生效**，而代码看起来完全正常
    //
    // 为什么这不可能被测出来：**当前 7 条反应里没有任何一条落在这个组合**
    //（superconduct 600/4000、flash_freeze 300/2000，其余全 0）。
    // 所以判据「amplify 生效」在今天与「不生效」观察不到差别 ——
    // 它是一个**只有在改动之后才会显形**的洞。
    //
    // 这与第 80/85 轮记的同一个陷阱：
    // **只要输入落不到分界线上，关于分界线的断言都是空的。**
    //
    // # 修法
    //
    // 两个字段各管各的，各有自己的判据。
    // ⚠️ 查表本身**必须**留在 `res.reaction` 非空的守卫里。
    //
    // 我第一版把查表提到条件之外，于是每次命中都执行
    // `REACTIONS[res.reaction as ReactionKey]` —— 而无反应时
    // `res.reaction` 是**空串**，`REACTIONS['']` 是 undefined，
    // 紧接着读 `.amplifyPct` 就抛：
    //
    //	TypeError: Cannot read properties of undefined (reading 'amplifyPct')
    //
    // 既有测试（`replay_discard.test.ts` 等 4 个文件、35 个用例）**当场抓到**。
    // 那条 `if (res.statusDurationMs > 0)` 除了把门 amplify，
    // **顺带**把「无反应时不要查表」也挡住了 —— 一个副作用式的守卫。
    //
    // 拆耦合时必须把它显式补回来，否则就是拿一个偶发崩溃换另一个潜伏洞。
    const reactKey = res.reaction as ReactionKey
    const reactSpec = reactKey ? REACTIONS[reactKey] : undefined
    if (reactSpec && reactSpec.amplifyPct > 0) {
      e.amplifyPermille = BigInt(reactSpec.amplifyPct)
    }
    if (res.statusDurationMs > 0) {
      const react = res.reaction
      const spec = reactSpec ?? REACTIONS[react as ReactionKey]
      if (react === 'flash_freeze' || react === 'superconduct') e.frozenMs = spec.statusDurationMs
      if (react === 'overheat') e.stunnedMs = spec.statusDurationMs
      if (react === 'armor_break' && spec.armorShredPermille > 0) {
        // 削甲：statusDurationMs 内目标护甲被削 spec.armorShredPermille 千分比
        // （hitEnemy 构建 Defender 时折进有效护甲）；
        // 击退：一次性右推（stepEnemyMotion 的 knockback 分支消费后清零）。
        e.armorShredMs = spec.statusDurationMs
        e.armorShredPermille = BigInt(spec.armorShredPermille)
        e.knockback += BigInt(spec.knockback)
      }
    }

    this.score += Number(damageScore(this.scoreRules, res.totalDamage))
    this.pushFloat(
      e.x,
      e.y,
      String(Number(damageScore(this.scoreRules, res.totalDamage))),
      res.crit ? '#ffd33d' : '#e6edf3',
      res.crit ? 20 : 16,
    )
    this.emit({ type: 'hit', x: p.x, y: p.y, damage: res.totalDamage, crit: res.crit })
    this.record(this.tick, 'hit', e.uid, Number(damageScore(this.scoreRules, res.totalDamage)), res.crit ? 1 : 0)

    // 元素使用统计
    if (p.element) {
      this.elementsUsed[p.element] = (this.elementsUsed[p.element] ?? 0) + 1
    }

    // 反应统计
    if (res.reaction) {
      this.reactionsCount++
      this.reactionsUsed[res.reaction] = (this.reactionsUsed[res.reaction] ?? 0) + 1
      // R15 旁路：只读事件，不触碰 emit/record/replay_hash/score。
      if (this.reactionTimelineEvents.length < REACTION_TIMELINE_LIMIT) {
        this.reactionTimelineEvents.push({
          wave: this.waveIndex + 1,
          tick: this.tick,
          reaction: res.reaction,
          enemy_uid: e.uid,
          damage: Number(res.reactionDamage),
        })
      } else {
        this.didTruncateReactionTimeline = true
      }
      const resisted = res.resistAppliedPermille < PERMILLE
      this.emit({
        type: 'reaction',
        reaction: res.reaction,
        x: e.x,
        y: e.y,
        damage: res.reactionDamage,
        resisted,
        existingElement,
        incomingElement: p.element,
      })
      this.pushFloat(
        e.x,
        e.y - 40n,
        REACTIONS[res.reaction].name,
        resisted ? '#8b949e' : '#7ee787',
        15,
      )
      this.record(this.tick, 'reaction', e.uid, reactionIndex(res.reaction))
    }

    // ⚠️ steam_burst / overheat 的溅射范围伤害。
    //
    // # 设计与 I-6
    //
    // `replay_hash` 仅覆盖 S 段（构筑快照），服务端**不**重算事件流
    // （battle_collections.go：replay_hash 只封长 ≤64，store as-opaque）。
    // 所以溅射事件只需「本局自身哈希稳定」，而非「服务端可独立验证」 ——
    // 它不影响 replay_skills 段，因而不影响当前 I-6 校验。
    //
    // # 口径
    //
    // - 伤害 = reactionDmg >> 2（定点）。来源是**本次命中的
    //   `res.reactionDamage`**——双端已通过 `resolveHit` 逐位一致
    //   （formula_vectors.json 锁定），所以溅射伤害也一致。
    // - 源体 e 不计（自身已结算）。
    // - 溅射只造成伤害：不施元素层数、不写状态（overheat 的眩晕只作用
    //   主目标，与 steam_burst 的驱散护盾同口径）。
    // - 半径 = 反应表 `aoeRadius`（像素，×1000 转定点）。
    // - 邻居伤害走纯函数 `applyReactionSplash`：护甲 → 护盾 → 扣血，
    //   不掷骰、不暴击、不施层、**不触发反应**
    //   （forceReaction 为空且邻居身上挂的已有元素 + 技能元素不再配对生成
    //   新反应 —— 否则反应就会在溅射目标上**再次**爆开，
    //   形成指数级连锁。`res.reaction == ''` 守住这一点）。
    // - 目标集合确定：`this.enemies` 数组顺序 + 距离 ≤ 半径 + 存活。
    //   两者皆由种子决定（刷怪洗牌 / 坐标由 levelgen 产出），故同种子
    //   同行。`dist2` 用 bigint 避免浮点，不存在跨端漂移。
    // ⚠️ 触发条件**显式列出两条反应**，不泛化成「任何 aoeRadius > 0」——
    // burn_cloud 将来接上的非零半径语义是火区（持续伤害），
    // 而 corrosion_spread 的 aoeRadius 是**层数传播半径**（2026-10-20 起非零），
    // 两者都不是伤害溅射。泛化会让层数传播凭空多出伤害事件。
    if ((res.reaction === 'steam_burst' || res.reaction === 'overheat') && res.reactionDamage > 0n && reactSpec !== undefined && reactSpec.aoeRadius > 0) {
      this.triggerReactionAoe(e, reactKey, res.reactionDamage, att)
    }
    // burn_cloud 的持续火区（2026-12-15，产品最佳判断最小实现）。
    // 以命中点为圆心，半径 = 反应表 aoeRadius，持续 4 秒；每秒伤害 =
    // 本次 reactionDamage × 50%。不触发反应/不施加层数/不消耗 rng。
    if (res.reaction === 'burn_cloud' && res.reactionDamage > 0n && reactSpec !== undefined && reactSpec.aoeRadius > 0) {
      this.triggerBurnCloud(e, res.reactionDamage)
    }
    // corrosion_spread 的层数传播（2026-10-20，DECISIONS D2）。
    // 只写层数、不造成伤害、不再触发反应 —— 见 triggerCorrosionSpread 的说明。
    if (res.reaction === 'corrosion_spread' && reactSpec !== undefined && reactSpec.spreadStacks > 0) {
      this.triggerCorrosionSpread(e, reactSpec.aoeRadius, reactSpec.spreadStacks, att)
    }
    // 地形联动。地形自身负责判定弹丸是否经过它（updateXxx 内部已做空间判定），
    // 因此这里只需传入元素与伤害，不需要坐标。
    for (const t of this.terrains) {
      // 传入命中位置：地形要判断"这一发是否真的打在地形上"，
      // 否则站在远处的油桶会被任意位置的火焰点燃（见 Terrain.onHit 注释）。
      if (t.onHit(p.element, res.totalDamage, p.x, p.y)) {
        this.terrainUsed.push(t.kind)
        this.emit({ type: 'terrain', kind: t.kind, x: t.x, y: t.y })
        this.record(this.tick, 'terrain', terrainIndex(t.kind), t.x, t.y)
      }
    }

    if (res.killed) {
      e.dead = true
      this.kills++
      this.score += Number(killScore(this.scoreRules, e.isBoss))
      this.emit({ type: 'kill', x: e.x, y: e.y, boss: e.isBoss })
      this.record(this.tick, 'kill', e.uid, e.isBoss ? 1 : 0)
      // 蓄能塔充能：满则给全场敌人上该敌人身上的主元素
      const dom = dominantOf(e) ?? 'fire'
      for (const t of this.terrains) {
        if (t.onKillCharging(dom, this.currentAttacker().elementCap, this.terrainCtx())) {
          if (!this.terrainUsed.includes(t.kind)) this.terrainUsed.push(t.kind)
          this.emit({ type: 'terrain', kind: t.kind, x: t.x, y: t.y })
          this.record(this.tick, 'terrain', terrainIndex(t.kind), t.x, t.y)
        }
      }
    }
    return true
  }

  /**
   * steam_burst / overheat 的溅射范围伤害（第 160 轮起两条反应共用）。
   *
   * 对「已命中触发该反应的敌人」周围 `aoeRadius` 内、存活的其他敌人，
   * 造成 `reactionDmg >> 2`（25%）的二次伤害。
   *
   * # 二次伤害为何不用 `hitEnemy`
   *
   * `hitEnemy` 是投射体命中专用：它从 `Projectile` 里读伤害/元素/滚点，
   * 并在结算后**施加元素层数** (`applyElementStacks`)。溅射如果复用它会：
   *   - 把技能元素再次施加到邻居身上（触发第二次 steam_burst / overheat）；
   *   - 消耗 `this.rng.roll`（rng 顺序偏移 → 整局事件流改动 → 哈希变化）。
   *
   * 所以这里调用纯函数 `applyReactionSplash`：只做护甲 → 护盾 → 扣血，
   * 不掷骰、不暴击、不施加元素层数、不触发反应。
   *
   * ⚠️ t41：曾把 splash 塞进 resolveHit 的 SkillDamage，那条路径会再乘
   * DIRECT_WEIGHT(400‰)，「25%」实收只有 10%（默认 Attack=100 时 11%），
   * 与卡面文案不符。现在 reactionDamage >> 2 就是最终基准伤害。
   * 两端公式一致（formula_vectors.json），I-6 不受影响。
   *
   * # 确定性
   *
   * - 先判死亡：`e.dead` 已结算过的敌人跳过（不重复结算同一个死体）。
   * - 距离 `≤ rr`（含边界）、`this.enemies` 数组顺序。
   *   刷怪洗牌与坐标均由 levelgen 的 LCG 产出，所以同种子同行；
   *   `dist2`/`toFixed` 全定点，无浮点。
   */
  private triggerReactionAoe(origin: Enemy, key: ReactionKey, reactionDmg: bigint, att: Attacker): void {
    const spec = REACTIONS[key]
    const rr = toFixed(spec.aoeRadius)

    //
    // 2026-10-10 实现 steam_burst 范围伤害（aoeRadius 恢复 120）；
    // 第 160 轮 overheat 爆炸（aoeRadius 恢复 90）复用同一条管线，
    // 半径各自取自触发反应自己的表项（`REACTIONS[key]`）。
    // 引擎 `hitEnemy` 在反应触发后、以命中敌人为圆心、半径
    // aoeRadius 搜索邻居，造成 reactionDmg >> 2（25%）的二次伤害。
    // I-6 安全：溅射伤害来自 applyReactionSplash（formula_vectors.json 锁定），
    // 不进入 replay_skills 段，因而不影响 I-6 的 S-段校验。
    const splash = reactionDmg >> 2n
    if (splash <= 0n) return
    for (const e of this.enemies) {
      if (e.dead || e.uid === origin.uid) continue
      if (dist2(origin.x, origin.y, e.x, e.y) > rr * rr) continue

      const def = new Defender(e.hp, e.shield, e.armorShredMs > 0
        ? (e.armorPermille > e.armorShredPermille ? e.armorPermille - e.armorShredPermille : 0n)
        : e.armorPermille)

      // t41：25% 是最终基准，不再过 resolveHit 的 0.4 权重与暴击。
      const splashRes = applyReactionSplash(def, splash)
      e.hp = def.hp
      e.shield = def.shield

      if (splashRes.damage > 0n) {
        this.score += Number(damageScore(this.scoreRules, splashRes.damage))
        this.emit({ type: 'hit', x: e.x, y: e.y, damage: splashRes.damage, crit: false })
        this.record(this.tick, 'hit', e.uid, Number(damageScore(this.scoreRules, splashRes.damage)), 0)
      }
      if (splashRes.killed) {
        e.dead = true
        this.kills++
        this.score += Number(killScore(this.scoreRules, e.isBoss))
        this.emit({ type: 'kill', x: e.x, y: e.y, boss: e.isBoss })
        this.record(this.tick, 'kill', e.uid, e.isBoss ? 1 : 0)
        const dom = dominantOf(e) ?? 'fire'
        for (const t of this.terrains) {
          if (t.onKillCharging(dom, att.elementCap, this.terrainCtx())) {
            if (!this.terrainUsed.includes(t.kind)) this.terrainUsed.push(t.kind)
            this.emit({ type: 'terrain', kind: t.kind, x: t.x, y: t.y })
            this.record(this.tick, 'terrain', terrainIndex(t.kind), t.x, t.y)
          }
        }
      }
    }
  }

  /**
   * corrosion_spread 的层数传播（2026-10-20，DECISIONS D2）。
   *
   * # 与 triggerReactionAoe 的三处语义差别（也是它单独成方法的原因）
   *
   * 1. **不造成伤害** —— 只写元素层数，不消耗 RNG、不产生 hit/kill 事件；
   * 2. **不触发新反应** —— 直接写 `stacks`，不走 `applyElement` 的反应判定。
   *    若走它，每个被传播的敌人都可能**立即**触发新反应，传播链指数级扩散
   *    —— 这正是 D2 拍板时列为必答问题的风险；
   * 3. **clamp 到 elementCap** —— 与 `applyElement` 同一上限，否则层数会越过
   *    反应伤害公式的输入上界。
   *
   * 层数本身不计分（无伤害）；被传播的敌人后续命中时产生的反应伤害
   * 走常规计分路径。I-6：事件流不进 replay_skills 段，与溅射同口径。
   */
  private triggerCorrosionSpread(origin: Enemy, radius: number, stacks: number, att: Attacker): void {
    if (stacks <= 0 || radius <= 0) return
    const rr = toFixed(radius)
    const cap = att.elementCap
    const add = BigInt(stacks)
    for (const e of this.enemies) {
      if (e.dead || e.uid === origin.uid) continue
      if (dist2(origin.x, origin.y, e.x, e.y) > rr * rr) continue
      let next = (e.stacks.get('corrosion') ?? 0n) + add
      if (next > cap) next = cap
      e.stacks.set('corrosion', next)
    }
  }

  /**
   * burn_cloud 的持续火区（2026-12-15，D2 最佳判断最小实现）。
   *
   * 产品假设：每秒造成「生成火区那次反应伤害」的 50%，持续 4 秒，
   * 半径取 `REACTIONS.burn_cloud.aoeRadius`（100 像素），按 tick 均摊。
   * 中心固定在触发它的敌人当时所处位置（即命中位置）。
   * Go 侧 `applyBurnCloud` 同口径。
   *
   * 每 tick 走 `applyReactionSplash`（护甲/护盾同溅射），不施层、
   * 不触发反应、不消耗 rng、不进入 replay_skills 段（I-6 安全）。
   * 击杀与得分口径与 reaction splash 一致。
   */
  private triggerBurnCloud(origin: Enemy, reactionDmg: bigint): void {
    const spec = REACTIONS.burn_cloud
    this.burnClouds.push({
      x: origin.x,
      y: origin.y,
      radius: toFixed(spec.aoeRadius),
      dps: (reactionDmg * BigInt(BURN_CLOUD_DPS_PERMILLE)) / PERMILLE,
      remainingMs: BURN_CLOUD_MS,
    })
  }

  /** 推进所有燃烧云；到时移除，击杀/计分口径同 reaction splash。 */
  private updateBurnClouds(): void {
    if (this.burnClouds.length === 0) return
    // 500‰ × 50ms / 1000 = 25（每 tick 占 dps 的 1/40）；整数，BigInt 安全。
    const tickBase = BigInt((BURN_CLOUD_DPS_PERMILLE * TICK_MS) / 1000)
    const survivors: typeof this.burnClouds = []
    for (const cloud of this.burnClouds) {
      cloud.remainingMs -= TICK_MS
      if (cloud.remainingMs <= 0) continue
      const tickDamage = (cloud.dps * tickBase) / PERMILLE
      if (tickDamage <= 0n) {
        survivors.push(cloud)
        continue
      }
      const rr2 = cloud.radius * cloud.radius
      for (const e of this.enemies) {
        if (e.dead || dist2(cloud.x, cloud.y, e.x, e.y) > rr2) continue
        const def = new Defender(e.hp, e.shield, e.armorShredMs > 0
          ? (e.armorPermille > e.armorShredPermille ? e.armorPermille - e.armorShredPermille : 0n)
          : e.armorPermille)
        const res = applyReactionSplash(def, tickDamage)
        e.hp = def.hp
        e.shield = def.shield
        if (res.damage > 0n) {
          this.score += Number(damageScore(this.scoreRules, res.damage))
          this.emit({ type: 'hit', x: e.x, y: e.y, damage: res.damage, crit: false })
          this.record(this.tick, 'hit', e.uid, Number(damageScore(this.scoreRules, res.damage)), 0)
        }
        if (res.killed) {
          e.dead = true
          this.kills++
          this.score += Number(killScore(this.scoreRules, e.isBoss))
          this.emit({ type: 'kill', x: e.x, y: e.y, boss: e.isBoss })
          this.record(this.tick, 'kill', e.uid, e.isBoss ? 1 : 0)
        }
      }
      survivors.push(cloud)
    }
    this.burnClouds = survivors
  }

  private applyAoe(p: Projectile, origin: Enemy, radius: number): void {
    const rr = toFixed(radius)
    for (const e of this.enemies) {
      if (e.dead || e.uid === origin.uid) continue
      // 溅射目标也必须记进 hitSet。原实现不记，于是「穿透 + 溅射」组合下
      // 同一敌人会被反复结算：每穿透一个主目标就再跑一次 applyAoe。
      // 内容表里「电磁栅栏」Pierce 12 / AoeRadius 50 就是这个组合。
      if (p.hitSet.has(e.uid)) continue
      if (dist2(origin.x, origin.y, e.x, e.y) > rr * rr) continue
      if (this.hitEnemy(p, e, true)) {
        p.hitSet.add(e.uid)
      }
    }
  }

  private currentAttacker(): Attacker {
    const base = this.cfg.attacker
    const lv = this.cfg.level
    return {
      attack: base.attack + this.buffs.attackPermille,
      // ⚠️ 第 73 轮：这里夹一层 `min(PERMILLE)`。
      //
      // 消费侧的判据是 `roll >= PERMILLE - critPermille`
      // （damage.ts:348，与 Go 的 damage.go:359 同式）。
      // 当 critPermille > 1000 时右边变成**负数**，而 roll 是 0..9999 ——
      // 于是判据恒真，**每一发都暴击**。
      //
      // # 为什么能超过 1000
      //
      // `Attacker.CritPermille` 的文档写着「**0..1000 约定**」
      // （Go 侧 damage.go:63 同样写着），但**两端都不执行它**：
      //
      //   装备侧  loadout_attacker.go 把词缀和夹到 MaxLoadoutCritPermille=500
      //   基础值  defaultAttacker() = 50
      //           → base.critPermille ≤ 550
      //   局内卡  applyAttribute 的 crit 卡 value: 80n，**无夹取**
      //
      // 每波恰好 1 张属性卡（`rollWaveCards` 的固定构成），
      // 最难关卡 10 波（levelgen.go 的 chapter 6），
      // 6 张 crit 卡 = 550 + 480 = **1030 > 1000**。
      //
      // 概率不高（每波 1/6 命中，最多 10 波，P(≥6) ≈ 0.2%），
      // 但这是**确定性**的：种子给定后必然如此。
      //
      // # 为什么是夹而不是「报错」
      //
      // 这是客户端的局内计算，服务端**不重算 replay_hash**
      // （只校验长度，battle_collections.go:318），
      // 所以夹取不会造成跨端哈希分歧。
      //
      // 而「报错」在这里无从谈起 —— 玩家无法选择抽到哪张卡，
      // 卡池是种子决定的。夹取是唯一能把越界值变成合法值的地方。
      //
      // # 为什么只夹 crit，不夹 attack / elementCoefPermille
      //
      // 那两个是**线性**消费（`d = skillDamage * (1000 + attack) / 1000`），
      // 越界只是数值变大，没有行为**悬崖**。
      // crit 是唯一有悬崖的：`permille - critPermille` 会变号。
      critPermille: minBig(base.critPermille + this.buffs.critPermille, PERMILLE),
      critMultiplierPermille: base.critMultiplierPermille,
      reactionMultPermille: base.reactionMultPermille,
      elementCap: (lv.element_cap ? BigInt(lv.element_cap) : base.elementCap) + this.buffs.elementCapBonus,
      reactionTier: BigInt(lv.max_reaction_tier || 1),
      elementCoefPermille: base.elementCoefPermille + this.buffs.elementCoefPermille,
      // 这三项**原样透传**，不与局内 Buffs 相加 ——
      // 因为它们的消费者不在伤害公式里：
      //   armorPermille    → defenseArmorPermille()（防线护甲，不走 currentAttacker）
      //   heatCapPermille  → 构造器注入 heat.capBonus
      //   mechanicPermille → applyMechanic 放大卡面数值
      //
      // 在这里相加会让它们**既*被计入*攻方又*被单独消费*** 一次，
      // 而 currentAttacker 的返回值也参与重放哈希 —— 多加一次就哈希不符。
      heatCapPermille: base.heatCapPermille,
      armorPermille: base.armorPermille,
      mechanicPermille: base.mechanicPermille,
    }
  }

  private updateTerrain(): void {
    const ctx = this.terrainCtx()
    for (const t of this.terrains) {
      const eff = t.update(TICK_MS, ctx)
      if (eff.blocked) {
        // 潮汐闸关闭：低层敌人无法通过，被挡在闸门右侧
        for (const e of this.enemies) {
          if (!e.burrow && Math.abs(Number(e.y - toFixed(t.y)) / 1000) < 60) {
            e.x = maxBig(e.x, toFixed(t.x))
          }
        }
      }
    }
  }

  private terrainCtx() {
    return {
      enemies: this.enemies,
      projectiles: this.projectiles,
      terrainTick: ELEMENT_PER_STACK_BASE / 8n,
      // ⚠️ 第 77 轮：元素层数上限必须**动态**取，不能写常量。
      //
      // 它是 `lv.element_cap` + 局内 `elementCapBonus` 的合成值
      // （与 `currentAttacker()` 里那一项同源），玩家还能靠
      // 「元素容器」卡（element_cap +1）抬高。
      //
      // 用 `currentAttacker()` 而不是各处重算：那是唯一一处
      // 已经把这个合成值算对的地方，重算就是**第二份实现**。
      elementCap: this.currentAttacker().elementCap,
      within: (tx: number, ty: number, r: number, x: bigint, y: bigint) => {
        const rr = toFixed(r)
        return dist2(toFixed(tx), toFixed(ty), x, y) <= rr * rr
      },
      enemiesInRadius: (x: number, y: number, r: number) => {
        const rr = toFixed(r)
        return this.enemies.filter((e) => !e.dead && dist2(toFixed(x), toFixed(y), e.x, e.y) <= rr * rr)
      },
      onKill: (e: Enemy) => {
        // ⚠️ 击杀分必须在这里记，与 hitEnemy 里的那条口径一致。
        // 原先只 kills++ 不加分，于是「用油桶火区烧死」与「用弹丸打死」
        // 同样一只怪差 500 分（BOSS 差 5000）—— 分数不再只取决于战果，
        // 还取决于敌人怎么死，直接影响上报的 score 与星级判定。
        this.kills++
        this.score += Number(killScore(this.scoreRules, e.isBoss))
        this.emit({ type: 'kill', x: e.x, y: e.y, boss: e.isBoss })
        this.record(this.tick, 'kill', e.uid, e.isBoss ? 1 : 0)
      },
      onTerrainTrigger: (kind: string, t: Terrain) => {
        this.terrainUsed.push(kind)
        this.emit({ type: 'terrain', kind, x: t.x, y: t.y })
        this.record(this.tick, 'terrain', terrainIndex(kind), t.x, t.y)
      },
    }
  }

  /**
   * 定点版的地形命中判定（第 158 轮）。
   *
   * ## 为什么改成接收定点参数
   *
   * 改前是 `withinTerrain(tx, ty, r, x, y)` 拿**逻辑单位**进来，
   * 内部做 4 次 `toFixed`（tx、ty、r、r）—— 每次一个 bigint 分配。
   * 而它全仓**只有一个调用点**（updateProjectiles 的挡弹判定），
   * 那是一个 `弹丸 × 子步进 × 地形` 的三重内层循环。
   *
   * 地形坐标在整场战斗中不变、`r` 恒为 100，所以这些转换的结果
   * **每次都相同**。现在每 tick 预计算一次（见 `updateProjectiles`），
   * 这里只剩减法与比较。
   */
  private withinTerrainFx(cx: bigint, cy: bigint, x: bigint, y: bigint): boolean {
    return dist2(cx, cy, x, y) <= TERRAIN_BLOCK_R2
  }

  private withinEnemy(e: Enemy, x: bigint, y: bigint): boolean {
    // 飞行与钻地：只有溅射/穿透能命中。
    //
    // 第 158 轮：`r = 28 + flyHeight * 0.1` 只取决于 `e.flyHeight`，
    // 而 flyHeight 是**出生即恒定**的内容表字段。
    // 改前每 tick 里每个弹丸对每个敌人都要重算 `toFixed(r)` 再自乘，
    // 而命中检测是 O(弹丸 × 敌人) —— 这是整个 tick 里调用次数最多的
    // bigint 分配。现在用 spawnEnemy 时算好的 `hitRadius2`，此处零分配。
    return dist2(e.x, e.y, x, y) <= e.hitRadius2
  }

  private pushFloat(x: bigint, y: bigint, text: string, color: string, size: number): void {
    const life = this.tuning.floatLifeMs
    this.floats.push({ x, y, text, color, lifeMs: life, maxLifeMs: life, size })
    if (this.floats.length > 60) this.floats.splice(0, this.floats.length - 60)
  }

  private updateFloats(): void {
    for (const f of this.floats) {
      f.lifeMs -= TICK_MS
      f.y -= 30n
    }
    compactInPlace(this.floats, (f) => f.lifeMs > 0)
  }

  // ---------- 波次结束 / 结算 ----------

  private checkWaveEnd(): void {
    if (this.spawnQueue.length > 0) return
    if (this.enemies.length > 0) return
    this.emit({ type: 'wave_clear', index: this.waveIndex })
    this.record(this.tick, 'wave', this.waveIndex, 1)

    const next = this.waveIndex + 1
    if (next >= this.cfg.level.waves.length) {
      // 通关语义：**清空全部波次且防线未破**。
      //
      // 这里曾经是 finish(true)，后来一度改成 kills >= totalEnemies
      // 以对齐服务端 —— 但那个口径是错的：
      // 漏怪的敌人已经扣了 base_hp（那就是「漏怪容忍度」的设计载体，
      // 见 stepEnemy / 抵达防线分支），若血还够却因为「漏过」而直接判负，
      // 等于同一件事惩罚两次且第二次更严。实测第 1 关默认构筑
      // kills=32 / leaked=7，于是永远无法通关。
      //
      // 现在两端统一为「清空即胜」：
      //   引擎：波次队列空 + 场上无敌人 + 防线未破
      //   服务端：kills + leaked >= 总怪数（两者都表示"这只怪已不再构成威胁"）
      //
      // totalEnemies > 0 是为了排除空关卡秒胜（见 beginWave 里的说明）。
      this.finish(this.totalEnemies > 0)
      return
    }
    this.phase = 'card_select'
    // ⚠️ 第 159 轮：每次发牌重置本波决策状态。
    //  - discardedMask：本波已弃牌的位掩码（原手牌下标），进 card_picks 编码
    //  - handSnapshot：原手牌 id 快照，把「弃了哪张」映射回原下标
    this.discardedMask = 0
    const cards = rollWaveCards(
      this.rng,
      this.cfg.equipped.map((s) => ({
        id: s.skillId,
        name: s.name,
        element: s.element,
        kind: s.kind,
      })),
    )
    this.handSnapshot = cards.map((c) => c.id)
    this.deck.setHand(cards)
    this.emit({ type: 'card_offer', cards })
  }

  /** 取牌（玩家选择）。取牌即结束本波选牌（第 159 轮）。 */
  takeCard(id: string): Card | null {
    if (this.phase !== 'card_select') return null
    // 索引必须在 take 之前取：take 后该卡已不在 hand 里。
    //
    // ⚠️ 记录的是**手牌下标**（0/1/2，弃牌之后的当次手牌），
    // 不是 cardIndex()。重放脚本按手牌下标解释，两者语义必须一致 ——
    // 混用会让重放选中完全不同的牌，且不会有任何报错。
    const handIdx = this.deck.hand.findIndex((c) => c.id === id)
    const card = this.deck.take(id)
    if (!card) return null
    this.applyCard(card)
    this.emit({ type: 'card_taken', card })
    this.record(this.tick, 'card', cardIndex(card))
    this.recordPick(this.encodeCurrentPick(handIdx))
    // ⚠️ 第 159 轮：取牌**总是**结束本波选牌。
    //
    // 改前只有取空手牌才结束，于是 UI 允许一波连点多张卡 ——
    // 而 card_picks 每波只记一项，第二张起在重放里必然对不上
    // （线上 100% 结算被拒的根因之一）。设计本义（I-2）是「三选一」，
    // UI 文案也写「点一张就装备上」；剩余手牌静默丢弃
    // （与 skipCards 同路径，不写事件 —— 原局玩家离开界面时也没有这个动作）。
    this.finishCardSelect()
    return card
  }

  /**
   * 把当前决策（discardedMask + 取牌下标/跳过）编码成 card_picks 项（第 159 轮）。
   *
   * `take = -1` 表示跳过。没弃过牌时保持旧值域（0/1/2 与 -1），
   * 保证最常见打法的编码与他端历史行为逐位一致。
   */
  private encodeCurrentPick(take: number): number {
    if (this.discardedMask === 0) return take
    return -(PICK_CODE_BASE + encodeDiscardCode(this.discardedMask, take))
  }

  /**
   * 记录本波决策到 card_picks（每波恰好一项；I-6 重放闭环的最后一环）。
   *
   * 取值语义（第 159 轮定稿，枚举表见文件头 `PICK_CODE_BASE`）：
   *   0/1/2        普通取牌（无弃牌），取牌当次的手牌下标
   *   -1           整波跳过（无弃牌）
   *   -(3+code)    本波弃过牌：code 同时编码「弃牌集合」与「取/跳」
   *
   * 守卫 `length <= waveIndex`：本波的第一项（也是唯一一项）。
   * 第 159 轮起每次 card_select 恰好消费一项（取牌即结束本波），
   * 「同一波第二次选择」这种状态已不存在；守卫保留为防御。
   *
   * ⚠️ 弃牌的副作用（refundHeat / 次数 / 手牌变化）由 code 在重放侧复现，
   * 但弃牌**不再写 record 事件** —— 那是第 66 轮的权宜（旧编码表达不了
   * 「弃的是哪张」），代价是「先弃 A 再弃 B」与「先弃 B 再弃 A」哈希不同。
   * 第 159 轮起事件流里只留 take/skip 的结果，弃牌顺序不再进哈希。
   */
  private recordPick(handIdx: number): void {
    if (this.cardPicks.length <= this.waveIndex) {
      this.cardPicks.push(handIdx)
    }
  }

  /**
 * 结束本波选牌：清空剩余手牌并进入下一波（第 66 轮新增）。
 *
 * # ⚠️ 这里**不能**为剩余手牌写 record 事件
 *
 * 第一版写了 `record(tick, 'card', cardIndex(c), 1)`，理由是
 * 「它们确实被丢弃了，应该记进事件流」。实测这是**错的**：
 *
 *   原局 ORIGCARD=401/30/1 401/506/0 **402/902/0** ...
 *   重放 REPLCARD=401/30/1 401/506/0 **401/902/1** ...
 *                                      ↑ tick 差 1 格、flag 差 1
 *
 * 根因：**原局根本没有「丢弃剩余手牌」这个动作**。
 * 玩家取 1 张就离开选牌界面，剩下那 2 张一直躺在 `deck.hand` 里，
 * 直到下一波的 `deck.setHand(cards)` 直接覆盖 —— 全程没有任何事件。
 *
 * 所以重放侧也不该造这个事件。`FIRSTDIFF@61` 精确定位到这一条：
 * 事件流一多，后续所有 tick 全部偏移 → replayHash 不同。
 *
 * # 为什么还需要这个函数（而不是继续用 `deck.size === 0`）
 *
 * 原来只有「拿光最后一张牌」才进下一波。玩家「取 1 张就走」的正常路径
 * 走不到那里，于是 `phase` 停在 `card_select`，
 * 重放侧下一 tick 又进 `applyReplayDecision` 消费脚本下一项 → 波次错位
 * （实测 `discardsLeft` 显示 wave 2 被进入两次）。
 *
 * 第 159 轮起：**取牌总是**走这里结束本波（改前只覆盖「取空手牌」的
 * 情形），take / skip / 弃空三条路径统一到本函数。用 `deck.drop` 静默
 * 清空剩余手牌（不消耗弃牌次数、不写事件）。
 */
private finishCardSelect(): void {
    for (const c of [...this.deck.hand]) {
      this.deck.drop(c.id)
    }
    this.beginWave(this.waveIndex + 1)
  }

  /** 本波弃牌的手牌位掩码（bit i = 原手牌第 i 张被弃；第 159 轮）。 */
  private discardedMask = 0

  /** 本波发牌时的原手牌 id 快照（在 checkWaveEnd 发牌后写，第 159 轮）。 */
  private handSnapshot: string[] = []

  /**
   * 弃牌（第 159 轮重写记录语义）。
   *
   * ⚠️ 弃牌**不再写 record 事件**（旧实现写 `cardIndex(card), 1`）。
   *
   * 那条事件的用途是让重放复现这次弃牌 —— 但「弃了哪张、弃了几张」
   * 现在由 card_picks 的位掩码编码携带（见 `PICK_CODE_BASE`），
   * 弃牌的全部副作用（refundHeat / 次数 / 手牌变化）在重放侧由
   * 解码路径复现。事件流里不再出现弃牌，于是**弃牌顺序也不进哈希**
   * （旧实现下「先弃 A 再弃 B」与「先弃 B 再弃 A」哈希不同，
   * 而玩家点击顺序本来就不是语义）。
   */
  discardCard(id: string): Card | null {
    if (this.phase !== 'card_select') return null
    const card = this.deck.hand.find((c) => c.id === id)
    if (!card) return null
    const r = this.deck.discard(id)
    if (!r.ok) return null
    this.heat.refundHeat(r.refund)
    this.emit({ type: 'card_discarded', card })
    // 记录到本波掩码：手牌在本次 offer 里的**原下标**（快照里查 id）
    const origIdx = this.handSnapshot.indexOf(card.id)
    /* v8 ignore next -- handSnapshot 恒含当前手牌（发牌时快照），不可达 */
    if (origIdx >= 0) this.discardedMask |= 1 << origIdx
    if (this.deck.size === 0) this.finishCardSelect()
    return card
  }

  /** 放弃全部手牌，直接进入下一波。不消耗弃牌次数，也不返还热量 */
  skipCards(): void {
    if (this.phase !== 'card_select') return
    // -1 = 整波跳过（无弃牌）；弃过牌时记位掩码编码（第 159 轮）——
    // 重放侧靠它复现那次/那几次 refundHeat 与手牌变化。
    this.recordPick(this.encodeCurrentPick(-1))
    this.finishCardSelect()
  }

  /**
   * 按重放脚本执行选牌决策（第 159 轮重写）。
   *
   * 语义：**每个 card_select 恰好消费一项脚本**，且与线上玩家的
   * 决策流逐事件对齐 —— 线上决策被冻结在同一个 tick 上
   * （见 `step()` 的时钟冻结说明），重放同样在本 tick 内完成决策。
   *
   * 脚本耗尽或编码越界时回退为「跳过整波」，保证重放一定能跑到底
   * （宁可哈希不符，也不要中途卡死让用户看到空白页）。
   *
   * ⚠️ 为什么不再有 while 循环 /「延后一 tick 收尾」：旧实现允许
   * 合成脚本在同一 tick 连点消费多项，导致两波决策挤进一项、波次错位。
   * 线上真实玩家做不到 50ms 内点三张卡，那个语义从来就不存在。
   */
  private applyReplayDecision(): void {
    const script = this.replayScript
    /* v8 ignore next -- 调用点已保证 replayScript !== null，此分支不可达 */
    if (script === null) return

    if (this.replayScriptPos >= script.length) {
      this.skipCards()
      return
    }
    const want = script[this.replayScriptPos++]

    // 负编码（第 159 轮）：-(3+code) = 弃牌掩码 + 取/跳
    if (want <= -PICK_CODE_BASE) {
      const decoded = decodeDiscardCode(-(want + PICK_CODE_BASE))
      if (!decoded) {
        this.skipCards()
        return
      }
      // 复现弃牌：按**原手牌顺序**（顺序不进哈希 —— 弃牌不写事件，
      // 热量返还与手牌状态只与「弃哪几张」有关）。
      for (let i = 0; i < 3; i++) {
        if (!(decoded.mask & (1 << i))) continue
        const id = this.handSnapshot[i]
        if (id !== undefined && this.deck.hand.some((c) => c.id === id)) {
          this.discardCard(id)
        }
      }
      if (decoded.take < 0) {
        this.skipCards()
        return
      }
      const rest = this.deck.hand[decoded.take]
      if (!rest) {
        this.skipCards()
        return
      }
      this.takeCard(rest.id)
      return
    }

    // 普通取牌：手牌顺序可能与原局不同（不同 seed 的洗牌结果），
    // 因此按**索引**取，而不是按卡牌 id —— 索引才是脚本记录的语义。
    if (want >= 0) {
      const target = this.deck.hand[want]
      if (!target) {
        this.skipCards()
        return
      }
      this.takeCard(target.id)
      return
    }

    // -1 与其余非法负值（如 -2）→ 整波跳过
    this.skipCards()
  }

  private applyCard(card: Card): void {
    if (card.kind === 'attribute' && card.effect) {
      this.applyAttribute(card.effect)
    } else if (card.kind === 'mechanic' && card.mechanic) {
      this.applyMechanic(card.mechanic)
    } else if (card.kind === 'skill' && card.skillId !== undefined) {
      // ⚠️ 判据用 `!== undefined` 而不是真值判断：
      // skillId === 0 曾经落进最后的隐式 else，卡被 consume 掉、
      // emit 了 card_taken，但什么也没发生 —— 玩家看到"获得技能卡"却没反应。
      // 内容表当前 id 从 1 开始所以不触发，但 id 空间没有"必须非 0"的保证。
      //
      // 技能卡：若已在槽内则升格，否则装入**空槽**
      const existing = this.skills.find((s) => s.skillId === card.skillId)
      if (existing) {
        // 升格：更高伤害 + 更高层数 + 更高穿透
        this.skills = this.skills.map((s) =>
          s.skillId === card.skillId
            ? {
                ...s,
                baseDamage: s.baseDamage + s.baseDamage / 5n,
                applyStacks: s.applyStacks + 1n,
                pierce: s.pierce + 1,
              }
            : s,
        )
      } else {
        const def = this.cfg.skills.get(card.skillId)
        if (def) {
          // 找**真正空着**的主动槽。
          //
          // ⚠️ 原来是 `findIndex(s => s.slot < ACTIVE_SLOTS && s.slot >= 0)`，
          // 而 skills 数组里每个元素就代表一个已占用的槽 ——
          // 于是这个表达式命中的永远是**第一个已占用**的槽，
          // 随后 `s.slot === slot ? {...新技能} : s` 直接把它替换掉。
          //
          // 后果：抽到任何**新**技能都会顶掉槽 0 的老技能，
          // 槽位数永远不增加。实测已装 [1,2] 时抽到技能 9：
          //   before = [1,2] slots=[0,1] → after = [9,2] slots=[0,1]
          // 技能 1 被销毁，而玩家的三选一白白消耗了一次机会。
          // （只有抽到**已装备**技能的卡才会"升格"，所以前期是净损失。）
          const activeSlots = new Set(
            this.skills.filter((s) => s.slot < this.activeSlots).map((s) => s.slot),
          )
          let free = -1
          for (let i = 0; i < this.activeSlots; i++) {
            if (!activeSlots.has(i)) {
              free = i
              break
            }
          }
          if (free < 0) {
            // 主动槽已满：升格一个伤害最高的技能（不消耗玩家的选牌机会）
            //
            // 槽满时最合理的处理不是"顶掉随机一个"，
            // 而是明确地告诉玩家"没位置了"—— 所以这里做的是
            // 「强化已有技能里伤害最高的那一个」，
            // 至少不会让玩家的构筑凭空少一个技能。
            const best = this.skills
              .filter((s) => s.slot < this.activeSlots)
              .reduce<(typeof this.skills)[number] | null>(
                (acc, s) => (acc === null || s.baseDamage > acc.baseDamage ? s : acc),
                null,
              )
            if (best) {
              this.skills = this.skills.map((s) =>
                s.slot === best.slot
                  ? {
                      ...s,
                      baseDamage: s.baseDamage + s.baseDamage / 5n,
                      applyStacks: s.applyStacks + 1n,
                      pierce: s.pierce + 1,
                    }
                  : s,
              )
            }
            return
          }
          this.skills = [
            ...this.skills,
            {
              skillId: def.id,
              name: def.name,
              element: def.element as Element,
              kind: def.kind,
              heatCost: BigInt(def.heat_cost),
              cooldownMs: def.cooldown_ms,
              pierce: def.pierce,
              aoeRadius: def.aoe_radius,
              baseDamage: BigInt(def.base_damage),
              applyElement: (def.apply_element || def.element) as Element | '',
              applyStacks: BigInt(def.apply_stacks),
              projectileSpeed: def.projectile_speed,
              chain: def.chain,
              slot: free,
              cooldownRemaining: 0,
            },
          ]
        }
      }
    }
  }

  private applyAttribute(e: AttributeEffect): void {
    switch (e.kind) {
      case 'attack':
        this.buffs.attackPermille += e.value
        break
      case 'element_coef':
        this.buffs.elementCoefPermille += e.value
        break
      case 'crit':
        this.buffs.critPermille += e.value
        break
      case 'heat_cap':
        // ⚠️ 这里**只**写 heat.capBonus，不要在 Buffs 里再存一份。
        //
        // 而真正被 `HeatMeter.cap`（`get cap() { return HEAT_MAX + this.capBonus }`）
        // 读走的是后者 —— 前者成了**只写不读的镜像字段**。
        //
        // 危害不是"多占一点内存"，而是**陷阱**：
        // 实际没人维护的值（比如从别处加了 Buffs 却没同步 HeatMeter），
        // 而全绿的测试不会提示任何异常。
        this.heat.capBonus += e.value
        break
      case 'element_cap':
        this.buffs.elementCapBonus += e.value
        break
      case 'armor':
        this.buffs.armorPermille += e.value
        break
    }
  }

  private applyMechanic(m: MechanicEffect): void {
    // 机制卡强度加成（专精树第 3 层槽 1「机制改造」，8 个节点）。
    //
    // ⚠️ 这个 kind 此前在服务端 `EvaluateMastery` 的 switch 里**连 case 都没有**，
    // 于是 8 系 × 1 个节点 = 8 个真实节点完全惰性 ——
    // 玩家花点数点出「机制改造」，战斗里什么都不变。
    //
    // 语义：把卡面数值整体放大 (1000 + v)/1000。
    // 选"放大卡面数值"而不是"抽到好卡的概率更高"，是因为前者是确定性的
    // （重放时能逐位复现），后者需要改抽牌随机序列，
    // 而卡牌是客户端选的、改序列会与 I-6 的 CardPicks 闭环冲突。
    // 全程 bigint 运算（README 工程约束 8：禁止实数运算）。
    //
    // MechanicEffect.value 是 number（小整数计数），攻方是 bigint，
    // 所以先 Math.trunc 成整数再进 bigint 域 —— 内容表的机制卡面值
    // 全是整数，trunc 不会丢精度；真出现小数时是内容表错了，
    // 静默四舍五入会让"卡面显示 3、实际生效 2"这类问题更难查。
    const v = Number(
      mulDiv(
        BigInt(Math.trunc(m.value)),
        PERMILLE + this.cfg.attacker.mechanicPermille,
        PERMILLE,
      ),
    )
    switch (m.kind) {
      case 'pierce_bonus':
        this.buffs.pierceBonus += v
        break
      case 'chain_bonus':
        this.buffs.chainBonus += v
        break
      case 'aoe_bonus':
        this.buffs.aoeBonus += v
        break
      case 'free_discard':
        this.buffs.freeDiscard += v
        this.deck.discardsLeft += v
        break
      case 'overheat_guard':
        this.buffs.overheatGuard += v
        break
    }
  }

  private finish(win: boolean, stalemate = false): void {
    this.phase = win ? 'won' : 'lost'
    const stars = this.calcStars()
    if (win) {
      this.emit({ type: 'won', score: this.score, stars })
    } else {
      this.emit({ type: 'lost', score: this.score })
    }
    // 停滞必须**记进回放**：它是一个真实发生过的终局状态，
    // 而重放方要能复现"这局是被上限截断的"而不是"这局还在跑"。
    // 不记就等于哈希不覆盖这个结局 —— 同一场战斗，
    // 一次跑到上限结束、一次靠玩家操作结束，哈希会不同。
    if (stalemate) {
      this.record(this.tick, 'stalemate', this.tick)
    }
  }

  /**
   * 停滞检测：到达绝对 tick 上限就强制结束。
   *
   * ⚠️ 这不是"防玩家卡住"的兜底，而是**防引擎挂死**的兜底。
   *
   * 实测踩过：第 22/33/34 关因为「掩体挡弹丸 → 弹丸打不到敌人 →
   * 掩体永远打不破」的循环依赖，引擎**永久停在 wave 阶段** ——
   * 12000 tick 只杀 2~17 只怪，命中率掉到 1%，战斗不会自然结束。
   * 在真机上那意味着玩家盯着一个永远不结算的画面。
   *
   * 那个具体缺陷已修（见 updateProjectiles 里的注释），但：
   *   - 循环依赖/互斥这类缺陷很难靠"读代码看出来"杜绝
   *   - 任何未来的内容改动都可能再造一个
   *   - 挂死的代价（玩家永久卡在一局、无法退出、体力不返还）远高于误判
   *
   * 所以这里加一道**兜底**：超过预算就判负结束。
   *
   * 预算取 30000 tick = 1500s = 25 分钟：
   *   实测最慢的合法关卡是第 100 关 594s（11880 tick），
   *   30000 是它的 2.5 倍余量 —— 合法对局**不可能**触碰。
   *   而服务端对 duration_ms 的上界（1800s）比它更宽，
   *   避免出现"客户端结束了、服务端却认为时长非法"的不一致。
   */
  private checkStalemate(): boolean {
    // 终局守卫的 true 分支**不可达**：step() 开头已 `if (won||lost) return`（见 step），
    // checkStalemate 只在其后被调用，运行到这里时 phase 必非终局。是与 step 重复的
    // 双保险，保留但当前无法触达。
    /* v8 ignore next -- 见上：step 已拦终局，此守卫真分支不可达 */
    if (this.phase === 'won' || this.phase === 'lost') return false
    if (this.tick < MAX_BATTLE_TICKS) return false
    this.emit({ type: 'stalemate' })
    this.finish(false, true)
    return true
  }

  /** 星级由客户端算一遍供即时反馈；服务端会重算校验（I-6 的分工） */
  private calcStars(): number {
    const t = this.cfg.level.star_targets
    let s = 0
    for (const v of t) if (this.score >= v) s++
    return s
  }

  /** 结算上报数据（结构与 domain.SettleInput 一致） */
  settleInput(tokenId: number) {
    return {
      token_id: tokenId,
      result: this.phase === 'won' ? 'win' : 'lose',
      stars: this.phase === 'won' ? this.calcStars() : 0,
      score: this.score,
      kills: this.kills,
      leaked: this.leaked,
      hp_left: Number(this.baseHp),
      wave_reached: this.waveIndex + 1,
      duration_ms: Math.round(this.elapsedMs),
      shots: this.shots,
      hits: this.hits,
      reactions: this.reactionsCount,
      heat_max: Number(this.heat.maxHeatThisBattle),
      elements_used: this.elementsUsed,
      reactions_used: this.reactionsUsed,
      terrain_used: [...new Set(this.terrainUsed)],
      /** I-6 重放闭环：选牌决策序列，第三方据此复现原局 */
      card_picks: [...this.cardPicks],
      replay_hash: this.replayHash(),
      /**
       * 第 56 轮新增：前缀里的 S 段（技能槽配置）。
       *
       * 服务端用 `user_skill_slots` + `user_skills.level` + 内容表重算它并比对。
       * 这不需要任何战斗模拟 —— 与 replay_hash 整体不同，那个算不出来。
       *
       * 抓的是：伪造 base_damage（假报技能等级）、上报另一套技能、槽位错位。
       *
       * ⚠️ 第 64 轮：这里用 `buildSnapshotSegment()`（开战前冻结），
       * **不是** `replaySkillsSegment()`（读 this.skills，含局内取牌升格）。
       * 服务端比对的是 DB，而 DB 里没有局内升格这回事 ——
       * 用后者会让取过技能卡的正常对局被 422 判成作弊（约 86% 的真实对局）。
       */
      replay_skills: this.buildSnapshotSegment(),
    }
  }
}

// ---------- 工具 ----------

function dist2(x1: bigint, y1: bigint, x2: bigint, y2: bigint): bigint {
  const dx = x1 - x2
  const dy = y1 - y2
  return dx * dx + dy * dy
}

/** 整数平方根近似（牛顿法，避免 Math.sqrt 的浮点不确定） */
function sqrtApprox(n: bigint): bigint {
  if (n < 2n) return n
  let x = n
  let y = (x + 1n) / 2n
  while (y < x) {
    x = y
    y = (x + n / x) / 2n
  }
  return x
}

function dominantOf(e: Enemy): Element | null {
  let best: Element | null = null
  let bestStacks = 0n
  for (const el of ELEMENT_ORDER) {
    const v = e.stacks.get(el) ?? 0n
    if (v > bestStacks) {
      best = el
      bestStacks = v
    }
  }
  return best
}

function reactionIndex(k: ReactionKey): number {
  return REACTION_ORDER.indexOf(k) + 1
}

function terrainIndex(kind: string): number {
  const order = ['oil_drum', 'tidal_gate', 'rotor_vane', 'collapse_wall', 'charge_tower']
  return order.indexOf(kind) + 1
}

function cardIndex(c: Card): number {
  // 三处防御性回退（`skillId ?? 0`、`effect ? :0`、`mechanic ? :0`）的落空分支**不可达**：
  // cardIndex 只被 record() 用于牌局中的真实手牌，而手牌全部由 CardDeck 造出——
  // skill 卡必带 skillId、attribute 卡必带 effect、mechanic 卡必带 mechanic（见 heatmap.ts）。
  // 缺字段的卡无从经公开 API 进入本函数。分派用的 kind 判定本身由 take/discard/skip 用例覆盖，
  // 这里整体豁免只影响这些永不触达的空值回退。
  /* v8 ignore next 3 -- 见上：卡片恒为良构，三处空值回退分支不可达 */
  if (c.kind === 'skill') return (c.skillId ?? 0) * 10
  if (c.kind === 'attribute') return 500 + (c.effect ? attributeIndex(c.effect.kind) : 0)
  return 900 + (c.mechanic ? mechanicIndex(c.mechanic.kind) : 0)
}

function attributeIndex(kind: string): number {
  return ['attack', 'element_coef', 'crit', 'heat_cap', 'element_cap', 'armor'].indexOf(kind) + 1
}

function mechanicIndex(kind: string): number {
  return ['pierce_bonus', 'chain_bonus', 'aoe_bonus', 'free_discard', 'overheat_guard'].indexOf(
    kind,
  ) + 1
}

/**
 * ⚠️ 第 70 轮删除：`uidOf(v) = Number(v % 100000n)`。
 *
 * 它唯一的调用点是射程内漏怪那一条，传入的是**伤害值**：
 * `record(tick, 'leak', uidOf(dmg))` —— 于是 `a` 变成了
 * 「漏怪伤害 mod 100000」，与敌人 uid 无关。
 *
 * 函数名说「取 uid」而实参是伤害值，说明写的时候想的是别的东西；
 * 且抵达防线那条路径写的是 `e.uid` —— 两条路径语义不一致。
 *
 * 留着它会让人以为「取 uid」是个通用工具而去复用它。
 * 需要「把大整数压进 number」时应该显式写 `Number(v % 100000n)`，
 * 让「为什么要取模」摆在现场。
 */
