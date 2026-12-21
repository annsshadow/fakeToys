// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// Package apitypes is the registry of API response types that are mirrored
// into TypeScript.
//
// # 为什么要有注册表
//
// `internal/tygen` 需要知道「哪些 Go 类型要变成 TS interface、TS 里叫什么」。
// 把这份清单放在**类型旁边**（而不是藏在生成器里）有两个好处：
//
//  1. 加一个响应类型时，**必须**在这里登记 —— 忘了登记，它就不会出现在
//     TS 侧，于是前端会缺一个类型（但不会报错，因为前端可以自己编）；
//  2. 守卫测试（tygen_test.go）能核对「注册表里的每个类型都真的出现在
//     生成物里」，两侧不会悄悄漂移。
//
// # 命名约定
//
// TS 名 = Go 类型名（`AdminLevelView` → `AdminLevelView`）。
// 刻意**不加前缀**（比如 `Admin`）：Go 侧的类型名已经带了语义前缀，
// 再加一层会让 TS 侧出现 `AdminAdminLevelView` 这种噪音。
package apitypes

import (
	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/service"
	"github.com/laiyipao/server/internal/tygen"
)

// AdminRegistry 是后台 API 的响应类型注册表。
var AdminRegistry = tygen.Registry{
	// ── 关卡 ──
	{Name: "AdminLevelView", Go: service.AdminLevelView{}},
	{Name: "AdminLevelWaveView", Go: service.AdminLevelWaveView{}},
	// ── 技能 ──
	{Name: "AdminSkillView", Go: service.AdminSkillView{}},
	{Name: "AdminSkillsResp", Go: service.AdminSkillsResp{}},
	// ── 装备 / 宝石 / 皮肤 / 内容表 ──
	{Name: "AdminEquipmentView", Go: service.AdminEquipmentView{}},
	{Name: "AdminEquipmentResp", Go: service.AdminEquipmentResp{}},
	// ── 防线 ──
	{Name: "AdminDefenseView", Go: service.AdminDefenseView{}},
	// 2026-10-31（新一轮第 30 轮）：防线挑战记录视图。
	{Name: "AdminDefenseChallengeView", Go: service.AdminDefenseChallengeView{}},
	{Name: "AdminDefenseChallengesResp", Go: service.AdminDefenseChallengesResp{}},
	// ── 经济 / 商城 ──
	{Name: "AdminEconomyFlowView", Go: service.AdminEconomyFlowView{}},
	{Name: "AdminShopItemView", Go: service.AdminShopItemView{}},
	{Name: "AdminEconomyResp", Go: service.AdminEconomyResp{}},
	{Name: "AdminShopUpdateResp", Go: service.AdminShopUpdateResp{}},
	{Name: "AdminShopReorderResp", Go: service.AdminShopReorderResp{}},
	// 2026-10-31（新一轮第 3 轮）：后台订单列表类型此前只存在于
	// types.gen.ts（旧批次手工补的），未登记注册表 —— tygen 一跑就会把它
	// 删掉，管理端 EconomyView 的类型跟着断。这里补登记，消除静默漂移。
	{Name: "AdminOrderView", Go: service.AdminOrderView{}},
	{Name: "AdminOrdersResp", Go: service.AdminOrdersResp{}},
	// ── 公告 / 兑换码 / 审计 ──
	{Name: "AdminAnnouncementView", Go: service.AdminAnnouncementView{}},
	{Name: "AdminRedeemCodeView", Go: service.AdminRedeemCodeView{}},
	{Name: "AdminAuditLogView", Go: service.AdminAuditLogView{}},
	// 2026-10-31（新一轮第 17 轮）：兑换码使用记录视图。
	{Name: "AdminRedeemUsageView", Go: service.AdminRedeemUsageView{}},
	{Name: "AdminRedeemUsagesResp", Go: service.AdminRedeemUsagesResp{}},
	// ── 响应信封（handler 直接返回它们，前端写的就是这层）──
	{Name: "AdminLoginResp", Go: service.AdminLoginResp{}},
	{Name: "AdminMeResp", Go: service.AdminMeResp{}},
	{Name: "AdminLogoutResp", Go: service.AdminLogoutResp{}},
	{Name: "AdminLevelsResp", Go: service.AdminLevelsResp{}},
	{Name: "AdminLevelResp", Go: service.AdminLevelResp{}},
	{Name: "AdminWavesResp", Go: service.AdminWavesResp{}},
	{Name: "AdminRegenerateResp", Go: service.AdminRegenerateResp{}},
	{Name: "AdminSkillResp", Go: service.AdminSkillResp{}},
	{Name: "AdminUsersResp", Go: service.AdminUsersResp{}},
	{Name: "AdminUserResp", Go: service.AdminUserResp{}},
	{Name: "AdminUserDetailResp", Go: service.AdminUserDetailResp{}},
	{Name: "AdminVerificationView", Go: service.AdminVerificationView{}},
	{Name: "AdminGrantResp", Go: service.AdminGrantResp{}},
	{Name: "AdminBattlesResp", Go: service.AdminBattlesResp{}},
	{Name: "AdminRecomputesResp", Go: service.AdminRecomputesResp{}},
	// C13 留存 cohort（admin 只读聚合）：未来 cohort 的 Dn 由 d1Ready/d7Ready 表达。
	{Name: "RetentionCohortView", Go: service.RetentionCohortView{}},
	{Name: "AdminDefensesResp", Go: service.AdminDefensesResp{}},
	{Name: "AdminShopItemResp", Go: service.AdminShopItemResp{}},
	{Name: "AdminAnnouncementsResp", Go: service.AdminAnnouncementsResp{}},
	{Name: "AdminAnnouncementResp", Go: service.AdminAnnouncementResp{}},
	{Name: "AdminRedeemCodesResp", Go: service.AdminRedeemCodesResp{}},
	{Name: "AdminRedeemCodeResp", Go: service.AdminRedeemCodeResp{}},
	{Name: "AdminAuditLogsResp", Go: service.AdminAuditLogsResp{}},
	{Name: "AdminReactionsResp", Go: service.AdminReactionsResp{}},
	// ── 共享的内容表类型（`/config` 与后台用的是同一份）──
	{Name: "SeedEnemy", Go: domain.SeedEnemy{}},
	{Name: "SeedSkill", Go: domain.SeedSkill{}},
	{Name: "SeedRecipe", Go: domain.SeedRecipe{}},
	{Name: "SeedEquipment", Go: domain.SeedEquipment{}},
	{Name: "SeedGem", Go: domain.SeedGem{}},
	{Name: "SeedSkin", Go: domain.SeedSkin{}},
	{Name: "QualityInfo", Go: service.QualityInfo{}},
	{Name: "ReactionSpec", Go: domain.ReactionSpec{}},
	{Name: "MasteryFamily", Go: domain.MasteryFamily{}},
	// 2026-10-21（二轮审计 P1）：`MasteryNode` 必须一起登记 ——
	// 否则 `MasteryFamily.Nodes` 的元素类型是「未注册的 struct」，
	// 生成器只能内联展开（能work，但生成物会变得很长且脆）。
	{Name: "MasteryNode", Go: domain.MasteryNode{}},
	{Name: "RatingWeights", Go: domain.RatingWeights{}},
	{Name: "TerrainPlacement", Go: domain.TerrainPlacement{}},
	{Name: "Spawn", Go: domain.Spawn{}},
	{Name: "LevelSummary", Go: domain.LevelSummary{}},
	{Name: "ChapterInfo", Go: service.ChapterInfo{}},
	{Name: "ScoreRules", Go: domain.ScoreRules{}},
	{Name: "SkillRules", Go: domain.SkillRules{}},
	{Name: "GameConfig", Go: service.GameConfig{}},
	{Name: "Dashboard", Go: service.Dashboard{}},
	{Name: "ReactionCount", Go: service.ReactionCount{}},
	// R18 反应伤害贡献聚合（次数仍以 ReactionCount/物化视图为准）。
	{Name: "ReactionDamageImpactItem", Go: service.ReactionDamageImpactItem{}},
	{Name: "ReactionDamageImpactResp", Go: service.ReactionDamageImpactResp{}},
	// R19 玩家反应伤害贡献（次数取 reactions_used，按当前 user + 30 天窗口）。
	{Name: "MeReactionDamageImpactItem", Go: service.MeReactionDamageImpactItem{}},
	{Name: "MeReactionDamageImpactResp", Go: service.MeReactionDamageImpactResp{}},
	// R20 战斗效率趋势（me/admin 同结构）。
	{Name: "BattleEfficiencyBucket", Go: service.BattleEfficiencyBucket{}},
	{Name: "BattleEfficiencyAIInsight", Go: service.BattleEfficiencyAIInsight{}},
	{Name: "BattleEfficiencyResp", Go: service.BattleEfficiencyResp{}},
	// R21 玩家卡点教练（跨局真实数据聚合，辅助非权威）。
	{Name: "LevelCoachAdvice", Go: service.LevelCoachAdvice{}},
	{Name: "LevelCoachItem", Go: service.LevelCoachItem{}},
	{Name: "LevelCoachResp", Go: service.LevelCoachResp{}},
	{Name: "DauPoint", Go: service.DauPoint{}},
	{Name: "StageFunnel", Go: service.StageFunnel{}},
	{Name: "AdminUserView", Go: service.AdminUserView{}},
	{Name: "AdminBattleView", Go: service.AdminBattleView{}},
	// R15 战报逐次反应时间线（展示性归因，非结算凭据）。
	{Name: "ReactionTimelineEvent", Go: domain.ReactionTimelineEvent{}},
	{Name: "ReactionTimeline", Go: domain.ReactionTimeline{}},
	{Name: "AdminBattleDetailView", Go: service.AdminBattleDetailView{}},
	{Name: "AdminBattleDetailResp", Go: service.AdminBattleDetailResp{}},
	{Name: "RecomputeSide", Go: service.RecomputeSide{}},
	{Name: "RecomputeView", Go: service.RecomputeView{}},
	{Name: "RecomputeLevelStat", Go: service.RecomputeLevelStat{}},
	{Name: "RecomputeSummary", Go: service.RecomputeSummary{}},
	// 2026-10-21（二轮审计 P2-11）：重算档位状态**必须**进注册表 ——
	// 此前前端手写了一份同名类型，于是「唯一事实源」当场破功：
	// 改 Go 侧的 json tag，前端不会红。
	{Name: "RecomputeModeState", Go: service.RecomputeModeState{}},
	{Name: "RecomputeTotals", Go: service.RecomputeTotals{}},
	{Name: "RecomputeEngineCounters", Go: service.RecomputeEngineCounters{}},
}

// Header 是生成物顶部的说明。
//
// ⚠️ 版权头必须由生成器自己输出（R91）：生成物是入库的源码，
// 手工补头会在下一次 `go run ./cmd/tygen` 时被覆盖掉。
const Header = `// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 本文件是**生成物**，请勿手工编辑。
//
// 来源：laiyipao/server/internal/service/adminviews.go 与 internal/domain 的响应类型，
// 由 laiyipao/server/cmd/tygen 生成。
//
// 重新生成：
//     cd laiyipao/server && go run ./cmd/tygen
//
// 守卫：server/internal/tygen/tygen_test.go 会把生成结果与本文件逐字节比对，
// 改了 Go 侧的类型而不重新生成 → 测试变红。
//
// 为什么要有它：后台此前 15 个端点的响应是手写的 map[string]any，
// 形状由裸 SQL 决定，前后端两侧都没有事实源 —— 于是前端字段名拼错
// 不报错（"列恒空"），测试 fixture 又按前端形状写（每条都测得绿）。
// 现在两端从同一份定义派生：改一个字段名，两端同时红。
`
