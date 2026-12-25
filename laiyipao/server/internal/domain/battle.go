// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import (
	"errors"
	"fmt"
	"time"
)

// 战斗结算校验（防作弊）。
//
// 我们刻意**不在服务端跑战斗引擎** —— 那需要 Go/TS 双引擎逐位对齐，
// 成本与漂移风险都不可接受。改用行业标准的"上限校验"：
//
//  1. battle_token：开局下发一次性凭证，结算必须匹配未使用未过期的 token，
//     从根上杜绝重放同一份战报反复领奖。
//  2. 交叉约束：击杀数 ≤ 关卡总怪数、命中率 ≤ 100%、最短时长、分数速率上限。
//  3. 掉落封顶：按关卡理论上限裁剪。
//
// 而"分数正确性"由 I-6 的回放哈希保证 —— 任何人可用 battle_id 本地重放证伪。
// 两者是互补的：上限校验挡住极端构造，哈希提供可验证性。

var (
	// ErrTokenNotFound 表示 token 不存在。
	ErrTokenNotFound = errors.New("战斗凭证不存在")
	// ErrTokenUsed 表示 token 已被使用（重放）。
	ErrTokenUsed = errors.New("战斗凭证已被使用")
	// ErrTokenExpired 表示 token 已过期。
	ErrTokenExpired = errors.New("战斗凭证已过期")
	// ErrLevelMismatch 表示结算的关卡与凭证不符。
	ErrLevelMismatch = errors.New("结算关卡与战斗凭证不符")
	// ErrTooManyKills 表示击杀数超过关卡怪物总数。
	ErrTooManyKills = errors.New("击杀数超过该关卡敌人总数")
	// ErrTooShort 表示战斗时长不合理（秒通）。
	ErrTooShort = errors.New("战斗时长过短，数据不可信")
	// ErrScoreRateExceeded 表示得分速率超过上限。
	ErrScoreRateExceeded = errors.New("得分速率超过上限")
	// ErrInvalidHitRate 表示命中率越界。
	ErrInvalidHitRate = errors.New("命中率越界")
	// ErrWaveExceeded 表示波次超过关卡总波次。
	ErrWaveExceeded = errors.New("波次超过该关卡总波数")
	// ErrTooManyReactions / ErrTooManyLeaked / ErrInvalidField 用于上报字段的上界校验。
	// 缺了它们，客户端可以把任意大的值塞进任务进度与成就进度。
	ErrTooManyReactions = errors.New("反应次数超过理论上限")
	ErrTooManyShots     = errors.New("发射数超过该时长的物理上限")
	ErrTooManyLeaked    = errors.New("漏怪数超过该关总怪数")
	ErrInvalidField     = errors.New("上报字段非法")
	// ErrHPLeftExceedsBase 表示上报的剩余血量超过该关初始血量。
	//
	// ⚠️ 诚实标注：这不是刷分漏洞。`hp_left` 只写进 battle_records，
	// **不参与任何奖励计算**（星星与掉落都由分数决定）。
	// 它是数据完整性问题 —— 血量本身就是假的战报会让整个战报库失去分析价值。
	ErrHPLeftExceedsBase = errors.New("剩余血量超过该关初始血量")
)

// MaxReactionsPerHit 是一次开火最多能触发的反应次数：
// 主目标 1 次 + 溅射范围内至多 N-1 个额外目标。
// 取 8 覆盖当前最宽的溅射覆盖，留一点余量。
const MaxReactionsPerHit = 8

// MaxReactionsPerEnemy 是一整局里单只敌人最多能参与的反应次数上界。
// 一只敌人身上同时挂着 5 种元素、每种至多 element_cap 层；
// 对同一种元素再次施加同种元素不触发反应（LookupReaction 排除同元素），
// 所以每种元素最多贡献 element_cap 次反应机会。
// 取 5 元素 × 4 层 = 20 作为宽松上界。
const MaxReactionsPerEnemy = 20

// MaxShotsPerTickSlack 是每 tick 发射数上界相对「技能数」的余量倍数。
// 引擎的 updateAutoFire 对每个已装备技能每 tick 试射一次（主动槽 4 个），
// 留 8 倍余量给手动射击、弹道飞行中补射与未来改动。
const MaxShotsPerTickSlack = 8

// TickMs 是战斗逻辑步长（毫秒）。
//
// ⚠️ 必须与 miniapp/src/game/engine.ts 的 `export const TICK_MS = 50` 一致。
// 它决定两件事：回放重放的 tick 推进节奏（I-6 的哈希依赖它），
// 以及 maxShotsFor 推导出的发射数上界。
// 只改一边不改另一边，要么让所有已存战报的哈希对不上，
// 要么让上界放得比预想的松。TestTickMsMatchesClient 锁住这一点。
const TickMs = 50

// MaxReportedHeat 是允许上报的峰值热量上限。
// 真实值不会超过 HEAT_MAX(100) + 卡牌加成；留 10 倍余量后仍是硬上界。
const MaxReportedHeat = 1000

// fullStarTarget 返回最高一档星级门槛，缺档时返回 0。
//
// ⚠️ 取代原来的 `gl.StarTargets[len(gl.StarTargets)-1]`。
// 那个裸索引在空切片上会 panic（index out of range），而 recoverPanic
// 会把整场请求转成 500「服务内部错误」—— 攻击者用一个畸形关卡就能
// 稳定触发，且日志里只有一句"panic"。
//
// 当前不可达：StartBattle/SettleBattle 都走 domain.GenerateLevel() 现算，
// 生成器必定填 3 档。但关卡是网络数据、且 stats.go 提供了后台改关卡的入口，
// 所以这里必须有保护。
func fullStarTarget(gl GeneratedLevel) int64 {
	if len(gl.StarTargets) == 0 {
		return 0
	}
	return gl.StarTargets[len(gl.StarTargets)-1]
}

// MaxPlausibleDurationMs 是战斗时长的可信上界：24 小时。
//
// # 为什么必须有它
//
// `battle_records.duration_ms` 是 PG 的 **INTEGER**（int32，上限 2147483647），
// 而 SettleInput.DurationMs 是 Go 的 `int`（64 位）。此前 ValidateSettle 只判
// `DurationMs <= 0`，**没有上界**，于是上报 `duration_ms: 2147483648` 时：
//
//   - maxShotsFor 内部把它夹到 24h，所以发射数校验通过（那一层夹了）
//   - 而 game.go 的 INSERT 用的是**原始未夹紧**的值
//     → PG `ERROR 22003 integer out of range`
//     → failErr 兜底成 500
//
// 即：**校验过的值与入库的值不是同一个**。任何持有合法 token 的玩家
// 都能稳定把结算打成 500，而 500 的代价是客户端只会显示「服务内部错误」，
// 排查会滑向「服务端坏了」，同时混进服务故障告警把真正的故障淹掉
// （这正是 middleware.go 注释里描述过的代价）。
//
// # 为什么不静默夹紧
//
// 夹紧能让写入不报错，但战报里会记着一个**假的**时长 ——
// 而 duration 是分析「关卡耗时分布」的维度，写假值比写失败更糟。
// 数据不可信就该拒，这也是 ValidateSettle 开头写明的原则：
// 「静默修正会让刷子以为自己在正常游戏」。
const MaxPlausibleDurationMs = 24 * 60 * 60 * 1000

// maxShotsFor 返回给定时长下的物理发射数上界。
//
// ⚠️ 必须对 int64 溢出保持 fail-closed。
// 时长来自客户端上报，DurationMs 已经过 `> 0` 校验，
// durationMs = 2^62 时除法结果仍很大，再乘 8 会溢出成负数 ——
// 负数比较会让所有上报都通过，那比没有校验更糟。
// 这里先夹到 MaxPlausibleDurationMs（远超任何真实对局），保证后续运算不溢出。
//
// ⚠️ 本函数**只用于算上界**，不再承担「防御超出范围的值」的职责 ——
// 那是 ValidateSettle 里 MaxPlausibleDurationMs 判据的事。
// 留着夹取是为了 fail-closed：即使判据被移除也不会溢出成负数放行一切。
func maxShotsFor(durationMs int) int64 {
	if durationMs > MaxPlausibleDurationMs {
		durationMs = MaxPlausibleDurationMs
	}
	if durationMs <= 0 {
		return 0
	}
	return (int64(durationMs)/TickMs+1)*MaxShotsPerTickSlack + MaxShotsPerTickSlack
}

// BattleToken 是一次战斗的凭证。
type BattleToken struct {
	ID        int64
	UserID    int64
	LevelID   int
	Seed      int64
	IssuedAt  time.Time
	ExpiresAt time.Time
	UsedAt    *time.Time
	// Revived 标记本局开局时是否消耗了复活币。
	//
	// 复活币把额外血量加在引擎的「当前血量」上（baseHp = baseHpMax +
	// extra_base_hp，baseHpMax 不变），所以复活局的 hp_left 上界必须
	// 比关卡 base_hp 高出 ReviveExtraBaseHP(gl)。不读这个标记，
	// 合法复活局（漏怪少于 30%）会被 validateHPLeft 无条件拒绝。
	Revived bool
}

// IsUsable 判断 token 当前是否可用。
func (t BattleToken) IsUsable(now time.Time) error {
	if t.UsedAt != nil {
		return ErrTokenUsed
	}
	if now.After(t.ExpiresAt) {
		return ErrTokenExpired
	}
	return nil
}

// SettleInput 是客户端上报的结算数据。
type SettleInput struct {
	Result        string         `json:"result"` // win / lose
	Stars         int            `json:"stars"`
	Score         int64          `json:"score"`
	Kills         int            `json:"kills"`
	Leaked        int            `json:"leaked"`
	HPLeft        int            `json:"hp_left"`
	WaveReached   int            `json:"wave_reached"`
	DurationMs    int            `json:"duration_ms"`
	Shots         int            `json:"shots"`
	Hits          int            `json:"hits"`
	Reactions     int            `json:"reactions"`
	HeatMax       int            `json:"heat_max"`
	ElementsUsed  map[string]int `json:"elements_used"`
	ReactionsUsed map[string]int `json:"reactions_used"`
	TerrainUsed   []string       `json:"terrain_used"`
	ReplayHash    string         `json:"replay_hash"`
	// ReplaySkills 是回放前缀里的 S 段：技能槽配置（第 56 轮新增）。
	//
	// 服务端用 user_skill_slots + user_skills.level + 内容表重算它并逐字比对，
	// 不需要任何战斗模拟 —— 与 replay_hash 整体不同，那个算不出来（见 replayskills.go）。
	//
	// 抓的是：伪造底伤（等价于假报技能等级）、上报另一套技能、槽位错位。
	ReplaySkills string `json:"replay_skills"`
	// CardPicks 每波选中的手牌索引（-1 表示整波跳过）。
	//
	// ⚠️ 这是 I-6 重放闭环的最后一环：选牌会改变后续战斗，
	// 缺了它第三方无法复现原局，验真会把正常对局判成伪造。
	CardPicks []int `json:"card_picks"`
	// ReactionTimeline 逐次反应归因仅用于战报展示；服务端归一化后落库，不参与结算裁决/score/loot/replay_hash。
	ReactionTimeline ReactionTimeline `json:"reaction_timeline,omitempty"`
}

// SettleLimits 是校验阈值。
//
// ⚠️ 这里**只有时长一项**，分数速率上限刻意不进来。
//
// 曾经的 `MaxScorePerSec`（硬编码 50000）就在这个结构体里，
// 而第 1 关满分只有 19539 —— `min(sec*50000, full)` 永远取满分那一侧，
// 速率限制实际失效：上报 duration_ms=1000 就能合法拿满分、3 星。
// 那是星级门槛修复的连带回归（门槛从 78000 降到 14656 之后，
// 50000/秒 再也碰不到了）。
//
// 已改为由 `scoreCapFor` 按关卡动态推导（满分需多少秒），
// 与 100 关自动匹配，不需要逐个标定。之所以**不**把速率上限做成
// 可配置项：它必须与 `scoreCapFor` 用同一个锚点，
// 放进可配置结构体就多了一个「两处可能不同步」的面。
//
// 回归守卫：`battle_validate_test.go` 的 TestScoreCapNeverAllowsInstantFull
// （直接断言「短时长拿不到满分」，100 关全扫）。
type SettleLimits struct {
	// MinDurationMs 是「清完全部敌人」的最短合理时长。
	MinDurationMs int64
}

// ScoreFullAtSec 是「无关卡信息时的兜底满分时长」。
//
// ⚠️ 2026-10-20（DECISIONS D3）：速率锚点已改为**按关卡推导**
// （`speedAnchorSec` = 理论最短通关时长 × SpeedAnchorPermille）。
// 这个常量只在关卡没有波次数据（老数据 / 空波次）时兜底，
// 不再参与正常关卡的裁剪 —— 它当年取 60 秒就是为了「不误伤正常对局」，
// 代价是速率裁剪**从不生效**（已知边界第 5 条）。
const ScoreFullAtSec = 60

// SpeedAnchorPermille 是速率锚点相对「理论最短通关时长」的倍率（千分比）。
//
// # 标定依据（2026-10-20 实测）
//
//   - 理论最短时长 = Σ(每波刷怪时长)：波次是「场上清空才进下一波」
//     （engine 的 checkWaveEnd），所以即使 DPS 无限、敌人一出现就死，
//     也要等刷怪排布走完 —— 这是**严格下界**
//   - 第 1 关：下界 15.2s / 实测 194s（ratio 12.8）
//   - 第 100 关：下界 39.4s / 实测 594s（ratio 15.1）
//
// # ⚠️ 这个机制是「防速通闸」，不是「速度激励」
//
//	的语义是「通关时长 < 锚点 → 线性裁剪」：
//
// 快于锚点被裁、慢于锚点满分。所以锚点必须 **≤ 真实通关时长**，
// 否则正常玩家会被误伤（把 K 取大 = 裁掉正常对局）。
//
// 取 **9 倍** = 实测最小 ratio（第 10 关 10.1）的 0.89 倍：
// 六关实测样本（194/181/228/285/318/594s）全部在锚点之上，**零误伤**；
// 而速通（远快于理论下界的 9 倍）会被裁 —— 高关卡的闸真正接通了
// （第 100 关锚点 ≈ 351s，速通 200s 只拿 57%）。
//
// # 它不做什么（诚实标注）
//
// **不会奖励「打得快」**：快于锚点的分数被裁，慢于锚点拿满分 ——
// 这是负向闸而不是正向激励。要真正让「速度进分数」需要改星级或
// 加分机制（见 KNOWN_LIMITS 第 5 条），那是产品设计，不在本实现范围。
const SpeedAnchorPermille = 9000

// theoreticalClearSec 是关卡的理论最短通关时长（秒）。
//
// 波次推进是「场上敌人清空才进下一波」（engine 的 checkWaveEnd），
// 所以最短时长 = Σ(每波刷怪时长)；每波时长 = max(组内 Delay+(Count-1)*Interval)。
// 这是**严格下界**：即使敌人一出现就被秒，也要等刷怪排布走完。
func theoreticalClearSec(gl GeneratedLevel) int64 {
	var totalMs int64
	for _, w := range gl.Waves {
		var waveMs int64
		for _, s := range w.Spawns {
			end := int64(s.Delay) + int64(s.Count-1)*int64(s.Interval)
			if end > waveMs {
				waveMs = end
			}
		}
		totalMs += waveMs
	}
	if totalMs <= 0 {
		return 0
	}
	return totalMs / 1000
}

// speedAnchorSec 是速率裁剪的满分锚点（秒）。
//
// 关卡没有波次数据时回落到 ScoreFullAtSec（老数据兜底）。
func speedAnchorSec(gl GeneratedLevel) int64 {
	if lower := theoreticalClearSec(gl); lower > 0 {
		return lower * SpeedAnchorPermille / 1000
	}
	return ScoreFullAtSec
}

// validateHPLeft 校验上报的剩余血量：0 ≤ hp_left ≤ 该关初始血量。
//
// ⚠️ 此前**只校验下界**，于是 `hp_left` 可以上报任意大的值。
//
// 诚实标注：这不是**刷分漏洞** —— `hp_left` 只写进 battle_records，
// 不参与任何奖励计算（星星由分数决定，掉落由分数决定）。
// 它是**数据完整性**问题：一条写着"血量 999999"的战报，
// 让整个战报库失去分析价值，也让 I-6 的验真叙事站不住 ——
// 验真要证明"这局确实是这样打的"，而血量本身就是假的。
//
// 上界取 `gl.BaseHP`：引擎里 `baseHp` 只减不增
// （`baseHp -= dmg` / `baseHp = 0n`，没有任何恢复路径），
// 所以这个界是**紧**的。用生成器给出的 `gl.BaseHP`（已含关卡进度加成），
// 而不是章节表的裸值 —— 客户端读到的就是前者。
//
// 抽成具名函数而不是内联，是为了让测试走**同一条路径**：
// 测试里复刻一份逻辑就变成了同义反复 —— 它只能证明"复刻的那份对"，
// 证明不了"生产代码对"。
func validateHPLeft(gl GeneratedLevel, hpLeft int) error {
	if hpLeft < 0 {
		return fmt.Errorf("%w：剩余血量 %d", ErrInvalidField, hpLeft)
	}
	if int64(hpLeft) > gl.BaseHP {
		return fmt.Errorf(
			"%w：剩余血量 %d 超过该关初始血量 %d",
			ErrHPLeftExceedsBase, hpLeft, gl.BaseHP,
		)
	}
	return nil
}

// leakDamageNoArmor 复刻引擎「一只怪漏进防线」的未减甲伤害。
//
// 公式与 engine_enemy.go:164-173 的 leakDamageFor 一致，护甲参数取 0：
//   - 有攻击力的远程怪：baseHpMax × attack / LeakAttackerDivisor；
//   - 无攻击力的杂兵：baseHpMax / LeakDamageDivisor。
//
// ⚠️ 这是结算侧的唯一副本，两处不一致时校验只会变松或变紧、不会报错。
// 守卫：settle_hpleft_leak_test.go 用引擎自己的常量钉住数值。
func leakDamageNoArmor(baseHP, attack int64) int64 {
	if attack <= 0 {
		if baseHP > 0 {
			return baseHP / LeakDamageDivisor
		}
		return BreachDamageFallback
	}
	return baseHP * attack / LeakAttackerDivisor
}

// minLeakDamageFor 返回该关一只怪漏进防线时可能造成的**最小**伤害。
//
// 漏怪伤害不是常数（engine_enemy.go:164-173）：它随敌人攻击力变化，
// 还要再过防线护甲 applyArmor（damage.go:475-494）。护甲来自玩家装备与
// 局内卡牌（engine_enemy.go:207-209），而结算请求里没有构筑，
// 所以这里只能取「该关最弱敌人 + 护甲拉满」这个与玩家无关的下界。
//
// 未知敌人 ID 返回 0（不收紧）：宁可少校验，也不误杀真实玩家。
func minLeakDamageFor(gl GeneratedLevel) int64 {
	min := int64(-1)
	byID := EnemiesByID()
	for _, w := range gl.Waves {
		for _, sp := range w.Spawns {
			if sp.Count <= 0 {
				continue
			}
			en, ok := byID[sp.EnemyID]
			if !ok {
				return 0
			}
			d := applyArmor(leakDamageNoArmor(gl.BaseHP, en.Attack), MaxArmorPermille)
			if min < 0 || d < min {
				min = d
			}
		}
	}
	if min < 0 {
		// 空关卡：按无攻击力杂兵算（结算侧本来也没有更好的信息）。
		min = applyArmor(leakDamageNoArmor(gl.BaseHP, 0), MaxArmorPermille)
	}
	return min
}

// scoreCapFor 返回给定秒数下的得分上界。
//
// 规则：线性插值到**理论满分**，满分需 `speedAnchorSec(gl)` 秒。
//
// 锚点按关卡推导（2026-10-20，DECISIONS D3）：
// 理论最短通关时长 × SpeedAnchorPermille。此前的固定 60 秒
// 远小于任何真实通关时长（实测 146~594s），于是速率裁剪**从不生效** ——
// 那是已知边界第 5 条；现在锚点落在实测区间的上沿，机制才真的接通。
//
// ⚠️ 锚点必须是 MaxScore（理论满分，1000‰），不是 3 星门槛。
//
// 曾经用的是 fullStarTarget(gl) = StarTargets[2] = 理论满分 × 750‰，
// 于是裁剪上限只有理论满分的 75%，而实测默认构筑的正常分数
// 是理论满分的 130% 以上 —— **每一次干净通关都被裁剪**：
//
//	关 1   实测 19842 → 被裁到 14656
//	关 50  实测 25300 → 被裁到 18446
//	关 100 实测 46085 → 被裁到 35412
//
// 两层后果，第二层更严重：
//  1. 打得好的玩家被砍分，而客户端本地显示未裁剪值 ——
//     玩家看到 19842、结算后拿到 14656，且没有任何提示
//  2. `Clamped` 在几乎每一次正常胜利上都为 true，
//     于是这个本该用于发现伪造的信号变成噪声：
//     监控里 90% 的结算都"异常"，真正的伪造反而淹没在里面
//
// 裁剪的职责是"挡住不可能的分数"，不是"压住优秀玩家的分数"。
func scoreCapFor(gl GeneratedLevel, sec int64) int64 {
	full := gl.MaxScore
	if full <= 0 {
		// 老数据（加 MaxScore 之前写进 DB 的关卡行）没有这个字段。
		//
		// ⚠️ 这里**不能**回落到 fullStarTarget(gl)（= 3 星门槛）：
		// 那等于把刚修好的 bug 原样保留 —— 上限只有理论满分的 98%，
		// 于是恰好卡在边缘的诚实分数又会被裁。
		//
		// 也不能返回 0：上限为 0 会把所有分数清零，
		// 那是一个可被利用的拒绝服务（正常玩家直接loss奖励）。
		//
		// 正确做法是**反推**：3 星门槛 = 理论满分 × StarTargetRatio[2]，
		// 所以从 star3 乘回去就得到等价的上界。
		if star3 := fullStarTarget(gl); star3 > 0 {
			full = star3 * permille / StarTargetRatio[2]
		}
	}
	if full <= 0 || sec <= 0 {
		// 两个来源都缺 = 完全没有依据，fail closed。
		return 0
	}
	anchor := speedAnchorSec(gl)
	if anchor <= 0 {
		// 关卡连锚点都推不出来（空波次且无兜底）—— 同样 fail closed。
		return 0
	}
	if sec >= anchor {
		return full
	}
	// 先乘后除不会溢出（full 与 sec 都是小整数），
	// 且 sec < anchor 保证结果 < full。
	return full * sec / anchor
}

// SettleResult 是服务端裁剪后的最终结果。
type SettleResult struct {
	// 修正后的分数（可能被裁剪）
	Score int64
	Stars int
	// 各字段是否被裁剪，供后台风控与诊断
	Clamped     bool
	ClampReason string
	// 胜利判定由服务端根据是否漏怪完毕决定
	Win bool
	// 星级由服务端按关卡门槛重算，忽略客户端上报
	StarsRecomputed int
	// 掉落（按理论上限封顶）
	Loot map[string]int64
}

// MaxKillsFor 返回关卡允许的最大击杀数。
func MaxKillsFor(gl GeneratedLevel) int { return gl.TotalEnemies() }

// ValidateSettle 执行全部上限校验并返回裁剪后的结算结果。
//
// 注意：任何"数据不可信"的情况都返回 error 而非静默修正 ——
// 静默修正会让刷子以为自己在正常游戏，掩盖问题。只有"可安全裁剪"的
// 超限（例如掉落、星级）才做裁剪，并记录 Clamped 供后台观察。
func ValidateSettle(
	tok BattleToken,
	gl GeneratedLevel,
	in SettleInput,
	limits SettleLimits,
	now time.Time,
) (SettleResult, error) {
	// 1) token 校验
	if err := tok.IsUsable(now); err != nil {
		return SettleResult{}, err
	}
	if tok.LevelID != gl.ID {
		return SettleResult{}, ErrLevelMismatch
	}

	// 2) 击杀数不得超过关卡总怪数
	maxKills := MaxKillsFor(gl)
	if in.Kills < 0 || in.Kills > maxKills {
		return SettleResult{}, fmt.Errorf("%w：%d > %d", ErrTooManyKills, in.Kills, maxKills)
	}

	// 3) 波次不得超过总波次
	if in.WaveReached < 0 || in.WaveReached > gl.WaveCount {
		return SettleResult{}, fmt.Errorf("%w：%d > %d", ErrWaveExceeded, in.WaveReached, gl.WaveCount)
	}

	// 4) 时长必须为正
	//
	// ⚠️ 绝不能允许 0：DurationMs 是得分速率裁剪的分母，
	// 0 会让整段裁剪逻辑被跳过，任意大的分数都能通过。
	if in.DurationMs <= 0 {
		return SettleResult{}, fmt.Errorf("%w：%dms", ErrTooShort, in.DurationMs)
	}

	// 4b) 时长上界。
	//
	// ⚠️ 缺了这条，`duration_ms` 就是一个「校验过但写不进去」的字段：
	// battle_records.duration_ms 是 PG INTEGER（int32），
	// 上报 2147483648 会让 INSERT 报 `22003 integer out of range`，
	// 经 failErr 兜底成 500 —— 一次合法 token 就能稳定制造假 500，
	// 而假 500 会把真正的服务故障淹掉（middleware.go 注释里记着这个代价）。
	//
	// 这与 `shots` 那条是同一族的第三个缺口：
	//   - reactions 的上界由 shots 界定，而 shots 当时无上界 → 漏了控制量
	//   - 本条：shots 的上界由 durationMs 算，而 durationMs 当时无上界
	//     → **判据自己也是从一个无界的量算出来的**
	//
	// 判成 ErrInvalidField 而不是 ErrTooShort：两者都是 422，
	// 但「超出可信范围」与「太短」是不同的诊断，混在一起会让排查误方向。
	if in.DurationMs > MaxPlausibleDurationMs {
		return SettleResult{}, fmt.Errorf("%w：时长 %dms 超过可信上界 %dms（24 小时）",
			ErrInvalidField, in.DurationMs, MaxPlausibleDurationMs)
	}

	// 5) 秒通关检查。
	//
	// ⚠️ 位置有意义：它必须在下面「发射数物理上界」**之前**。
	// 一个 10ms 的结算里报 400 发，两个检查都会拒 ——
	// 但 ErrTooShort 说的是「这局时长不可信」，而 ErrTooManyShots
	// 说的是「你的发射数超了 10ms 能有的量」。对作弊者来说后者更精确，
	// 对排查的人来说前者才是根因（时长造假会连带把发射数一起造大）。
	// 两个检查都保留，调整顺序只影响报哪一个错，不影响放行判定。
	//
	// 失败局不查最短时长：秒退是合法行为。
	//
	// ⚠️ 「是否打完」必须用与下方通关判定**同一个判据**（击杀 + 漏怪 = 总怪数）。
	// 这里曾写 `in.Kills >= MaxKillsFor(gl)`：漏过一只的通关不算「打完」，
	// 于是 1 秒的假通关（38 杀 + 1 漏）绕过最短时长检查，照样拿到
	// win 的奖励与进度。
	if in.Result == "win" && enemiesResolved(gl, in.Kills, in.Leaked) && int64(in.DurationMs) < limits.MinDurationMs {
		return SettleResult{}, fmt.Errorf("%w：%dms < %dms", ErrTooShort, in.DurationMs, limits.MinDurationMs)
	}

	// 6) 发射数必须有**物理上界**，不只是非负。
	//
	// ⚠️ 这是上一轮修复留下的洞，必须补。
	// 反应次数的上界原本写成 `in.Reactions <= in.Shots * MaxReactionsPerHit`，
	// 而 Shots 当时只校验了「非负」和「hits <= shots」。
	// 于是上报 {"shots":125000000,"hits":125000000,"reactions":1000000000}
	// 能让上界正好变成 1e9 —— 而 1e9 正是那条校验要挡的值。
	// 约束了被保护量（reactions）却没约束控制量（shots），等于没约束。
	//
	// 上界来自引擎的物理节奏：逻辑步长 TickMs=50ms，
	// updateAutoFire 对每个已装备技能每 tick 最多试射一次，
	// 主动槽上限 4 个。留 MaxShotsPerTickSlack 倍余量
	// 容纳手动射击与未来改动，但仍比"无界"紧了几个数量级：
	// 30 秒的一局上界 4808 发，而攻击者原本能报 1.25 亿。
	if in.Shots < 0 || in.Hits < 0 {
		return SettleResult{}, ErrInvalidHitRate
	}
	maxShots := maxShotsFor(in.DurationMs)
	if int64(in.Shots) > maxShots {
		return SettleResult{}, fmt.Errorf("%w：发射 %d > %d（%dms 内物理上限）",
			ErrTooManyShots, in.Shots, maxShots, in.DurationMs)
	}
	if in.Hits > in.Shots {
		return SettleResult{}, fmt.Errorf("%w：命中 %d > 发射 %d", ErrInvalidHitRate, in.Hits, in.Shots)
	}
	// 有击杀却一次都没发射过 = 上报不可能来自真实战斗。
	//
	// ⚠️ 这里挡的是「约束了被保护量却没有约束控制量」的同族变体：
	// kills 是掉落的输入，shots 是它唯一的物理来源。shots=0 时
	// 上面的反应上界恒为 0，而 kills 仍可报满、掉落照拿。
	if in.Kills > 0 && in.Shots == 0 {
		return SettleResult{}, fmt.Errorf("%w：击杀 %d 但发射数为 0", ErrInvalidHitRate, in.Kills)
	}
	if in.Reactions < 0 {
		// ⚠️ 第 68 轮：这条原本是**匿名** errors.New，而
		// `isSettleRejection` 遍历的是一份硬编码的哨兵清单 ——
		// 匿名错误不在其中，于是语义上的「上报被拒」变成 500。
		//
		// 代价与 README 记的三个哨兵完全相同：
		// 客户端只显示「服务内部错误」，排查会滑向「服务端坏了」
		// 而不是「这个上报不可信」；且它混进服务故障告警，把真故障淹掉。
		//
		// 完备性守卫（sentinel_classification_test.go）此前没抓到，
		// 因为它用 go/ast 只认**顶层 var GenDecl** ——
		// 函数体里的 `errors.New(...)` 位于 ReturnStmt 的 CallExpr，
		// 根本扫不到。
		return SettleResult{}, fmt.Errorf("%w：反应次数 %d 不能为负",
			ErrTooManyReactions, in.Reactions)
	}
	// 反应次数上界。取两个上界的较小者：
	// ① Shots * MaxReactionsPerHit —— 一次开火最多触发 N 次反应
	//    （主目标 1 次 + 溅射范围内至多 N-1 个额外目标）。
	//    shots=0 时 reactions 必须为 0：没开火不可能有反应。
	// ② maxKills * MaxReactionsPerEnemy —— 每只敌人身上最多
	//    ELEMENT_ORDER.length 种元素各 element_cap 层，
	//    单种元素的反应每被施加一层最多触发 1 次。
	// 第二个上界不依赖 shots，因此在 shots 上界被绕过时仍然有效。
	//
	// ⚠️ 两个乘法都要防溢出：shots 已是 int，*8 在 32 位平台会溢出，
	// maxKills*20 同理。Go 的 int 在 64 位平台是 64 位，
	// 但攻击者可以把 Shots 设到接近 maxShotsFor 的上限再乘 8 ——
	// 上面的 maxShotsFor 已把时长夹到 24 小时，192 万 × 8 远在 int64 内，
	// 这里是防御性的一层，保证上界永远单调不减。
	maxReactions := int64(in.Shots) * MaxReactionsPerHit
	if absMax := int64(maxKills) * MaxReactionsPerEnemy; absMax < maxReactions {
		maxReactions = absMax
	}
	if int64(in.Reactions) > maxReactions {
		return SettleResult{}, fmt.Errorf("%w：%d > %d", ErrTooManyReactions, in.Reactions, maxReactions)
	}
	// 其余上报字段的上界（同样是任务进度的输入，不能放任）
	if in.HeatMax < 0 || in.HeatMax > MaxReportedHeat {
		return SettleResult{}, fmt.Errorf("%w：峰值热量 %d", ErrInvalidField, in.HeatMax)
	}
	if in.Leaked < 0 || in.Leaked > maxKills {
		return SettleResult{}, fmt.Errorf("%w：漏怪 %d > %d", ErrTooManyLeaked, in.Leaked, maxKills)
	}
	// 2b) 守恒：一只怪只能被结算一次（击杀或漏怪）。
	//
	// ⚠️ 两个各自的上界**不等于**守恒：kills=maxKills 且 leaked=maxKills
	// 同时满足上面的检查，而引擎里每只怪只会落进其中一个计数。
	// 双计会让 enemiesResolved 无条件成立、掉落按满击杀发放。
	// 下面第 8 步注释里曾声称「守恒由上界保证」——那是不成立的推论。
	if int64(in.Kills)+int64(in.Leaked) > int64(maxKills) {
		return SettleResult{}, fmt.Errorf("%w：击杀 %d + 漏怪 %d 超过该关总怪数 %d",
			ErrTooManyLeaked, in.Kills, in.Leaked, maxKills)
	}
	// 复活局的开局当前血量 = base_hp + ReviveExtraBaseHP(gl)，
	// 因此 hp_left 合法上界要相应抬高。用关卡副本抬高，而不是改
	// validateHPLeft 的签名 —— 后者是普通局的紧上界守卫，保持它不动
	// 才能继续钉死「非复活局 hp_left ≤ base_hp」。
	checkGL := gl
	if tok.Revived {
		checkGL.BaseHP += ReviveExtraBaseHP(gl)
	}
	if err := validateHPLeft(checkGL, in.HPLeft); err != nil {
		return SettleResult{}, err
	}
	// 2c) hp_left 与漏怪伤害的交叉校验。
	//
	// 每一只漏进防线的怪都会扣血（engine_enemy.go:68、:95），扣多少见
	// leakDamageNoArmor / minLeakDamageFor。这里只能校验**上界**：
	// 护甲是玩家侧未知量，所以用「最弱敌人、护甲拉满」的最保守下界。
	// 精确的等式校验在重放比对里（recompute_engine.go 对 hp_left 精确比较），
	// 那条路径才有引擎的真值。
	//
	// 利用方式：漏怪 L 只却报满血，让「胜利且防线还活着」的血量判据
	// （:665-667）与「全部漏怪」判据（:670-673）同时失去意义。
	if in.Leaked > 0 {
		if minDmg := minLeakDamageFor(gl); minDmg > 0 {
			maxHP := checkGL.BaseHP - int64(in.Leaked)*minDmg
			if maxHP < 0 {
				maxHP = 0
			}
			if int64(in.HPLeft) > maxHP {
				return SettleResult{}, fmt.Errorf(
					"2c) 漏怪 %d 只，剩余血量 %d 超过可能上界 %d（每只至少扣 %d）: %w",
					in.Leaked, in.HPLeft, maxHP, minDmg, ErrInvalidField)
			}
		}
	}
	// 集合类字段（元素/反应/地形/选牌/哈希）的边界。
	//
	// ⚠️ 这五个字段此前**完全无界**，而且它们直接落进 battle_records、
	// `reactions_used` 还会被运营看板的 GROUP BY 读走。
	// 「不参与奖励计算」不等于「不需要校验」——
	// 不校验它，它就进了数据库、进了报表、进了别人基于它做的决策。
	if err := validateReportCollections(gl, in); err != nil {
		return SettleResult{}, err
	}

	// 时长过短检查已上移到第 5 步（在发射数上界之前，理由见那里的注释）。
	// 这里只保留胜负判定所需的 win 标记。
	win := in.Result == "win"

	// 7) 得分上限：时长额度与理论满分取小
	res := SettleResult{}
	if in.Score < 0 {
		in.Score = 0
	}
	sec := int64(in.DurationMs) / 1000
	if sec < 1 {
		sec = 1
	}
	// ⚠️ 额度必须锚定「理论满分」，不能是硬编码的每秒分值。
	// MaxScorePerSec 曾是 50000，而第 1 关满分只有 19539 ——
	// 于是 min() 永远取满分那一侧，**速率裁剪彻底失效**：
	// 上报 duration_ms=1000 就能合法拿到满分、3 星。
	// 这是星级门槛修复的连带回归：门槛从 78000 降到 14656 之后，
	// 50000/秒 这个数再也碰不到了。
	//
	// 现在的规则是「至少要花 ScoreFullAtSec 秒才可能拿到满分」。
	// 裁剪与关卡自动匹配，不需要为 100 关逐个标定速率。
	maxScore := scoreCapFor(gl, sec)
	if in.Score > maxScore {
		res.Score = maxScore
		res.Clamped = true
		res.ClampReason = fmt.Sprintf("得分超时长额度：%d → %d（%ds 内上限，满分需 %ds）",
			in.Score, maxScore, sec, ScoreFullAtSec)
	} else {
		res.Score = in.Score
	}
	// 曾经这里有一段「res.Score == 0 时回落到 in.Score」的兜底，
	// 与上方「if in.DurationMs > 0 才裁剪」组合成完整绕过：
	// 上报 DurationMs=0 → 裁剪整段跳过 → 兜底把未裁剪的原始分数写回
	// → 分数任意大 → 星级恒 3 → 单局掉落触顶。
	//
	// 现在裁剪是无条件执行的、且 res.Score 走 if/else 显式赋值，
	// 这段兜底已成为死代码。更重要的是它**有可观测性危害**：
	// 「Score == 0 时回落」让"裁剪没执行"和"客户端确实报 0 分"无法区分，
	// 正是那种静默失效得以长期存在的形状。所以删掉，不保留。

	// 8) 胜利判定
	//
	// 语义是「清空全部波次且防线未破」，即每一只怪都已被解决 ——
	// 被击杀（kills）或漏进防线（leaked）都算解决。
	//
	// ⚠️ 曾经是 `in.Kills >= maxKills`，那个口径是错的：
	// 漏怪已经扣了 base_hp（那是"漏怪容忍度"的设计载体），
	// 血还够却因为漏过而直接判负，等于同一件事惩罚两次且第二次更严。
	// 实测第 1 关默认构筑 kills=32 / leaked=7，于是永远无法通关。
	//
	// 引擎侧口径同步为「波次队列空 + 场上无敌人 + 防线未破」，
	// 两端必须一致，否则客户端播通关动画而服务端回失败。
	//
	// 之所以仍要服务端裁决而不是纯信客户端：kills + leaked 的守恒
	// 由第 2b 步的显式校验保证（两者非负、各自 ≤ maxKills 且和 ≤ maxKills），
	// 上报不实的部分会在第 2/7 步被拒。
	res.Win = win && enemiesResolved(gl, in.Kills, in.Leaked)
	// 胜利时防线必须还活着：引擎在 BaseHP 归零的那一刻只会 Finish(false)。
	// hp_left=0 的「胜利」在真实战斗里不存在，只可能是伪造。
	if res.Win && in.HPLeft <= 0 {
		return SettleResult{}, fmt.Errorf("%w：胜利局剩余血量 %d 必须为正", ErrInvalidField, in.HPLeft)
	}
	// 胜利也不可能「全部漏怪」：守恒下 leaked=maxKills 等价于零击杀，
	// 而每只怪都破防的局只能判负。空关卡（maxKills=0）除外。
	if res.Win && maxKills > 0 && in.Leaked >= maxKills {
		return SettleResult{}, fmt.Errorf("%w：胜利局不可能全部漏怪（漏怪 %d = 总怪数 %d）",
			ErrTooManyLeaked, in.Leaked, maxKills)
	}

	// 9) 星级由服务端按门槛重算，不信任客户端上报
	res.StarsRecomputed = computeStars(res.Score, gl.StarTargets)
	if res.StarsRecomputed != in.Stars {
		res.Stars = res.StarsRecomputed
		if !res.Clamped {
			res.Clamped = true
			res.ClampReason = fmt.Sprintf("星级由客户端重算：%d → %d", in.Stars, res.StarsRecomputed)
		}
	} else {
		res.Stars = in.Stars
	}

	// 10) 掉落按关卡理论上限封顶
	res.Loot = computeLoot(gl, int64(res.Stars), int64(in.Kills), int64(maxKills), int64(in.Reactions))

	// 10b) 体力只在**通关**时回补（第 85 轮）
	//
	// ⚠️ 缺陷：`DropRates.EnergyOnWin`（=5）与 `LootCaps.MaxEnergyPerBattle`（=15）
	// **两个字段都在表里，但没有任何代码写过 `energy`**。
	// 而 `StartBattle`（`game.go`）会在 battle_start 扣 `gl.EnergyCost`。
	//
	// 于是能量是一条**单向棘轮**：只出不进。
	// 玩家打完一局扣 N、通关一分不返，余额单调下降直到 0，
	// 此后再也无法开战 —— 而界面上没有任何地方提示「体力不会回来」。
	//
	// # 为什么不在 `computeLoot` 里加
	//
	// `computeLoot` 有**两个**调用方：
	//
	//	battle.go:561      通关结算     ← 该给体力
	//	progression.go    挑战者窃取奖励 ← **不该给**（`ComputeLootExported`）
	//
	// `attacker_reward_isolation_test.go` 钉死了「窃取只按 `ComputeLoot` 的那几项算」，
	// 所以体力必须**只挂在结算路径上**，否则窃取也白送体力 ——
	// 那是「打别人的防线就能刷体力」，是个漏洞而不是奖励。
	//
	// 因此这里在 `computeLoot` **之外**补，刻意不改它的签名：
	// 改了就要动 `ComputeLootExported` 的导出契约，而它被 `cmd/vectors` 与
	// 契约向量共用。
	if res.Win {
		r := DefaultDropRates()
		caps := DefaultLootCaps()
		// 仍然走饱和算术：`EnergyOnWin` 将来被调大时自动被封顶拦住，
		// 不需要在这里再写一遍 `if e > cap`。
		if e := satMul(r.EnergyOnWin, 1, caps.MaxEnergyPerBattle); e > 0 {
			res.Loot["energy"] = e
		}
	}

	return res, nil
}

// enemiesResolved 报告这一局是否已把全部敌人解决（击杀或漏进防线）。
//
// 这是「通关」的唯一判据，最短时长检查与 Win 判定都必须用它：
// 两处各写一份时，漏怪的情形会在其中一处被当成「没打完」而豁免检查。
// 用减法而不是 kills+leaked 相加：后者在 leaked 为极大值时溢出成负数。
func enemiesResolved(gl GeneratedLevel, kills, leaked int) bool {
	maxKills := MaxKillsFor(gl)
	if kills < 0 || leaked < 0 || kills > maxKills {
		return false
	}
	return leaked >= maxKills-kills
}

// computeStars 按三档门槛计算星级。
func computeStars(score int64, targets []int64) int {
	stars := 0
	for _, t := range targets {
		if score >= t {
			stars++
		}
	}
	return stars
}

// DropRates 是掉落表（千分比，作用于满额掉落基数）。
// 刻意让"反应次数"影响掉落：鼓励玩家用搭配而非只堆伤害。
type DropRates struct {
	// CoinBase 是满额掉落基数（千分比口径下的基础值）。
	CoinBase int64 `json:"coin_base"`
	// CoinPerStar 是每颗星的额外金币。
	CoinPerStar int64 `json:"coin_per_star"`
	// CoinPerKill 是每次击杀的额外金币。
	CoinPerKill int64 `json:"coin_per_kill"`
	// ReactionBonus 是每 10 次反应额外金币（鼓励搭配而非只堆伤害）。
	ReactionBonus int64 `json:"reaction_bonus"`
	// KeysOnThreeStar 是三星通关的钥匙奖励。
	KeysOnThreeStar int64 `json:"keys_on_three_star"`
	// EnergyOnWin 是**通关返还**的体力。
	//
	// ⚠️ 2026-10-21（P4-6）：这个字段此前只在服务端，客户端不知道 ——
	// 于是选关页显示「体力消耗 6」，而实际净消耗是 1（6 - 5）。
	// 玩家看到的数与实际付出的数不是一回事。
	EnergyOnWin int64 `json:"energy_on_win"`
}

// DefaultDropRates 返回首版掉落表。
func DefaultDropRates() DropRates {
	return DropRates{
		CoinBase: 200, CoinPerStar: 150, CoinPerKill: 20,
		ReactionBonus: 30, KeysOnThreeStar: 1, EnergyOnWin: 5,
	}
}

// LootCaps 是掉落封顶（防刷子的硬上限，与关卡无关的全局天花板）。
type LootCaps struct {
	MaxCoinPerBattle   int64
	MaxKeysPerBattle   int64
	MaxEnergyPerBattle int64
}

// DefaultLootCaps 返回首版封顶。
func DefaultLootCaps() LootCaps {
	return LootCaps{MaxCoinPerBattle: 60000, MaxKeysPerBattle: 3, MaxEnergyPerBattle: 15}
}

// computeLoot 计算单局掉落并按封顶裁剪。
//
// ⚠️ 所有输入先夹到非负，且**封顶在加法之后、下溢检查之前**统一做。
// 曾经的写法是 `coin += (reactions/10)*ReactionBonus` 后再 `if coin > MaxCoin`：
// reactions 传 2^62 时乘法溢出成 -4611686018427387916，
// 于是 `coin > 60000` 为假、**裁剪被跳过**、负数金币直接进 grantWallet。
// 上游 ValidateSettle 现在会给 reactions 加上界，但 computeLoot 是导出 API
// （ComputeLootExported），不能把安全性寄托在"调用方都走校验"上。
func computeLoot(gl GeneratedLevel, stars, kills, maxKills int64, reactions int64) map[string]int64 {
	r := DefaultDropRates()
	caps := DefaultLootCaps()

	// 饱和加法：任一输入异常大时结果封顶在 MaxCoinPerBattle，
	// 不依赖中间值不溢出。satAdd 的契约保证结果 ∈ [0, cap]：
	// cap 经 nonNeg 归正、每个加数经 nonNeg 归零后再累加，
	// 所以这里不需要（也曾经多写过）一层 `if coin < 0` 兜底——
	// 那是 satAdd 引入之前的旧写法残留，结构性不可达。
	coin := satAdd(caps.MaxCoinPerBattle,
		r.CoinBase,
		satMul(int64(stars), r.CoinPerStar, caps.MaxCoinPerBattle),
		satMul(kills, r.CoinPerKill, caps.MaxCoinPerBattle),
		satMul(divNonNeg(reactions, 10), r.ReactionBonus, caps.MaxCoinPerBattle),
	)

	loot := map[string]int64{"coin": coin}
	if stars >= 3 {
		loot["keys"] = r.KeysOnThreeStar
	}
	return loot
}

// --- 饱和算术 ---
//
// 掉落计算的所有输入都来自客户端上报的结算报文。int64 乘法在极端输入下
// 会静默回绕成负数，而负数能骗过一切 `if x > cap` 形式的裁剪。
// 这三个辅助函数让"异常大的上报"变成"封顶"而不是"负数"。

func nonNeg(v int64) int64 {
	if v < 0 {
		return 0
	}
	return v
}

func divNonNeg(a, b int64) int64 {
	if b <= 0 {
		return 0
	}
	return nonNeg(a) / b
}

// satMul 返回 a*b，超过 cap 时封顶为 cap。不依赖中间值不溢出。
//
// ⚠️ cap 是**第三个**参数。把 cap 放中间是很容易犯的错
// （曾经就写成 satMul(cap, a, b) 然后传错，于是 cap 变成了乘数之一，
// 封顶值退化成 20 —— 而"永远不越界"的测试照样绿，
// 只有"极端输入应恰好顶到封顶"那条能抓住）。
func satMul(a, b, cap int64) int64 {
	a, b, cap = nonNeg(a), nonNeg(b), nonNeg(cap)
	if a == 0 || b == 0 || cap == 0 {
		return 0
	}
	// 先除后乘：a > cap/b 时直接返回 cap，避免 a*b 真的溢出。
	if a > cap/b {
		return cap
	}
	return a * b
}

// sumOverCap 判断各项之和是否**超过** cap，全程不溢出。
//
// # 为什么不能直接 `total += v`
//
// 累加器本身会 int64 回绕：两个 2^62 相加 = 2^63 = -9223372036854775808。
// 于是调用方拿一个**负数**去比 `> cap`，恒为假 → 上界形同虚设。
// 而每一项单独判 `v < 0` 或 `v <= cap` 都挡不住 —— 2^62 本身完全合法。
//
// 这与本项目已修的两处同族但不是同一个：
//   - `reactions <= shots*8` 而 `shots` 无上界 → 漏了控制量
//   - 速率裁剪分母 `duration_ms=0` → 分母为零让整段裁剪被跳过
//
// 这一处是**漏了产生被保护量的算术**。
//
// # 为什么不能用 satAdd 代替
//
// satAdd 在 cap 处**饱和**，返回值 ≤ cap，于是：
//   - 判 `total > cap` → 恒为假，上界被悄悄削弱成没有
//   - 判 `total >= cap` → 真实引擎「恰好达到理论上限」的合法对局被误拒
//
// sumOverCap 逐项在**相加之前**比较 `t > cap-sum`，超出即返回 true。
// 由于 `sum` 恒 ≤ cap，`cap-sum` 不会溢出，比较是精确的。
// 这样「恰好等于 cap」（合法）与「超过 cap」（拒绝）被干净区分。
func sumOverCap(cap int64, terms ...int64) bool {
	cap = nonNeg(cap)
	sum := int64(0)
	for _, t := range terms {
		t = nonNeg(t)
		if t > cap-sum {
			return true
		}
		sum += t
	}
	return false
}

// satAdd 把各项相加，任一项使总和超过 cap 时返回 cap。
//
// ⚠️ 它是**饱和**语义，与 sumOverCap 的「精确是否超界」不同。
// 判上界时用 sumOverCap；需要「不溢出地取一个有界和」时才用本函数
// （例如掉落封顶：超了就是取满，不需要知道超了多少）。
func satAdd(cap int64, terms ...int64) int64 {
	cap = nonNeg(cap)
	sum := int64(0)
	for _, t := range terms {
		t = nonNeg(t)
		if t > cap-sum {
			return cap
		}
		sum += t
	}
	return sum
}

// ComputeLootExported 是 computeLoot 的导出包装，供 service 层使用。
func ComputeLoot(gl GeneratedLevel, stars, kills, maxKills, reactions int64) map[string]int64 {
	return computeLoot(gl, stars, kills, maxKills, reactions)
}

// --- 诊断（L-1） ---

// DiagnoseInput 是失败诊断的输入。
type DiagnoseInput struct {
	LevelID      int
	FailedTimes  int
	WaveReached  int
	Kills        int
	TotalEnemies int
	ElementsUsed map[string]int
	Loadout      []Element
}

// Diagnose 是失败诊断结论。
//
// ⚠️ 这个 struct **直接进 HTTP 响应**（`GET /api/v1/diagnose` 由
// handler `c.JSON(res)` 原样返回），所以字段必须有 snake_case json tag。
//
// 曾经五个字段全都没 tag，于是 Go 按字段名原文序列化成 PascalCase，
// 而客户端 `stage.vue` 读的是小写 —— 症状是诊断卡整张空白
// （置信度%、标题、详情、建议全是 undefined）。这个是漏 tag，
// 不是设计：同文件其他下发 struct（`GeneratedLevel` / `SettleInput` /
// `SeedEnemy`…）一律带 tag。
//
// 不能靠「改客户端去读 PascalCase」来修：C1 契约要求跨端一律
// snake_case，其他 65 个端点全都合规，把唯一合规的读取点改成不合规
// 会让下一次对拍更难看。`TestDiagnoseJSONShapeIsSnakeCase` 钉住形状。
type Diagnose struct {
	Stage       string   `json:"stage"`       // stage
	Title       string   `json:"title"`       // one-line advice
	Detail      string   `json:"detail"`      // details
	Suggestions []string `json:"suggestions"` // actionable suggestions
	Confidence  int      `json:"confidence"`  // confidence 0..100

	// FailedTimes is the consecutive-loss count **computed by the server**.
	//
	// 2026-10-21 (P2-7): this number used to come from the client
	// (`?failed_times=`), and the client hardcoded it to 2 -- so EVERY
	// player saw the "stuck" diagnosis card on their first attempt.
	// The server already knows the real count (battle_records records
	// every result); letting the client guess is letting it make things up.
	FailedTimes int `json:"failed_times"`
	// Stuck means "actually stuck" = consecutive failures >= StuckThreshold.
	//
	// The client uses this to decide **whether to show the card at all**.
	// Without it the client showed it unconditionally, which turned the
	// diagnosis into a sentence that says the same thing to everybody.
	Stuck bool `json:"stuck"`
}

// StuckThreshold is how many consecutive losses count as "stuck".
//
// 2, not 1: losing once is normal (trying things out is part of the game);
// losing twice in a row is what says "the build might be the problem".
const StuckThreshold = 2

// DiagnoseFailure 分析玩家为何卡关，给出针对性建议。
//
// 设计意图（L-1）：原作玩家卡关时只能自己猜；我们直接把"被什么卡住"
// 量化出来。这里刻意区分"打得不够多"与"搭配不对"—— 前者建议升级，
// 后者建议换元素。如果两者混为一谈，诊断就退化成"升级更快一点"，
// 那还不如不说。
func DiagnoseFailure(in DiagnoseInput, gl GeneratedLevel) Diagnose {
	d := Diagnose{Confidence: 60}

	progressPct := 0
	if gl.TotalEnemies() > 0 && in.Kills > 0 {
		progressPct = int(in.Kills) * 100 / gl.TotalEnemies()
	}

	// 统计已装载元素
	have := map[Element]bool{}
	for _, e := range in.Loadout {
		have[e] = true
	}

	// 1) 反应触发过少 → 搭配问题
	totalElements := 0
	for _, v := range in.ElementsUsed {
		totalElements += v
	}
	reactionsLow := in.FailedTimes >= 2 && totalElements < in.Kills

	switch {
	case totalElements == 0:
		d.Stage = "no_element"
		d.Title = "你的技能几乎没有施加任何元素"
		d.Detail = fmt.Sprintf("本局共 %d 次击杀，但元素施加次数为 0 —— 元素反应系统完全没被用上。", in.Kills)
		d.Suggestions = append(d.Suggestions,
			"检查技能是否带元素：带元素的技能才会与敌人身上的元素触发反应",
			"开局先用单一元素铺层数，再用第二元素打出反应")
		d.Confidence = 90

	case reactionsLow:
		d.Stage = "low_reaction"
		d.Title = "元素反应触发过少，输出主要靠直接伤害"
		d.Detail = fmt.Sprintf("本局击杀 %d 个敌人，元素施加仅 %d 次。"+
			"反应伤害与面板攻击力无关，是低养成玩家翻盘的主要来源。", in.Kills, totalElements)
		d.Suggestions = append(d.Suggestions,
			"技能搭配至少覆盖 2 种元素，才能打出 7 条反应链中的多数",
			"优先选带「叠加层数」效果的技能，而不是只加大伤害的技能")
		d.Confidence = 80

	case len(have) < 3:
		d.Stage = "narrow_element"
		d.Title = "元素覆盖过窄，缺少可用的反应组合"
		d.Detail = fmt.Sprintf("当前只装载了 %d 种元素，敌人只要对这些元素高抗，你就没有任何反应可用。", len(have))
		d.Suggestions = append(d.Suggestions,
			"补齐到 3 种以上元素，用专精点压制点数换取反应链覆盖",
			"把与技能同系的装备穿上 —— 同系装备给反应伤害的加成是异系的 3 倍")
		d.Confidence = 75

	case progressPct < 30 && in.FailedTimes >= 2:
		d.Stage = "low_power"
		d.Title = "不是搭配问题，是硬实力不足"
		d.Detail = fmt.Sprintf("本局仅推进 %d%% 的敌人，且元素使用正常。"+
			"说明你的面板攻击力与反应倍率都偏低。", progressPct)
		d.Suggestions = append(d.Suggestions,
			"用金币升级已解锁技能等级（最便宜的成长）",
			"把钻石优先投在洗练宝石上，而不是抽更多装备")
		d.Confidence = 70

	default:
		d.Stage = "unclear"
		d.Title = "卡点不明显，需要更多数据"
		d.Detail = fmt.Sprintf("推进 %d%%，元素使用 %d 次。样本不足以归因。", progressPct, totalElements)
		d.Suggestions = append(d.Suggestions, "再失败一次即可获得更明确的诊断")
		d.Confidence = 40
	}
	return d
}
