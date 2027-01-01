// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"math"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/gofiber/fiber/v3"
	"github.com/gofiber/fiber/v3/middleware/compress"

	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/httpapi/httperr"
	"github.com/laiyipao/server/internal/service"
)

// Server 持有路由所需的依赖。
type Server struct {
	Svc *service.Service

	// 导出并发闸门：首次使用时按配置构造（见 export_gate.go）。
	exportsOnce sync.Once
	exports     *exportGate
}

// New 构造 Server。
func New(svc *service.Service) *Server { return &Server{Svc: svc} }

// Register 挂载全部路由。
func (s *Server) Register(app *fiber.App) {
	// CORS 的宽松程度取决于环境：dev 放行 `*`（前后端不同端口），
	// prod 默认一条 CORS 头都不发（等价只允许同源）。
	SetDevMode(s.Svc.Cfg().Env != "prod")
	// LOG_LEVEL 的消费方在此接线（第 4 轮）：访问日志按级别过滤。
	// 启动期固化 —— 热加载不覆盖它，与 JWT 签名器/限流桶同档。
	SetLogLevel(s.Svc.Cfg().LogLevel)
	// R69：httperr 的 503/500 日志接回同一套分级（warn / error）。
	httperr.SetLoggers(
		func(format string, args ...any) { logAt(logWarn, format, args...) },
		func(format string, args ...any) { logAt(logError, format, args...) },
	)
	app.Use(recoverPanic())
	// ⚠️ 安全响应头必须在**任何**会写响应体的中间件之前，
	// 否则拿不到它们的输出（与 compress 同理）。
	app.Use(securityHeaders())
	// ⚠️ 压缩必须放在**所有产生响应的中间件之前**，否则拿不到它们的输出。
	//
	// 加它的理由是实测数字，不是「JSON 该压缩」这种常识：
	//
	//   /api/v1/config 未压缩 **167,124 字节**
	//   gzip(BestSpeed)      31,322 字节（18.7%）
	//   gzip(Default)        23,964 字节（14.3%）   ← 省掉 85.7%
	//
	// 逐字段看，`levels` 一个字段就占 123,717 字节（74%），
	// 而且它是 100 关高度重复的结构 —— 压缩率天然就高。
	//
	// 客户端是**每次冷启动都拉一次**（`loadConfig` 只有内存内缓存，
	// 见 store/game.ts），所以这 163KB 是**每次启动**的固定流量。
	// 在移动网络下这是实打实的钱。
	//
	// 之前注释里写「压缩后约 60KB」—— 那个数字是错的（实测 163KB），
	// 而且「压缩后」指的是压缩前就已存在的 JSON 体积，不是 gzip 之后。
	// 已按实测数字改写。
	app.Use(compress.New())
	// R84：trace id 必须在 requestLogger 之前（访问日志要带 req=）。
	app.Use(traceMiddleware())
	app.Use(requestLogger())
	app.Use(cors(s.Svc.Cfg().CORSAllowOrigins))

	app.Get("/healthz", s.healthz)
	app.Get("/readyz", s.readyz)
	// 指标端点：仅在 METRICS_ENABLED=true 时注册。默认不挂，理由见
	// config.MetricsEnabled —— 缓存命中率对运维有意义、对公网无意义，
	// 多一个公开端点就多一个面，所以默认朝安全的一侧倒。
	if s.Svc.Cfg().MetricsEnabled {
		app.Get("/metrics", s.metrics)
	}

	v1 := app.Group("/api/v1")

	// ---- 玩家端 ----
	//
	// 路由组织约定：一律用**显式前缀**的 Group，不要用空前缀 Group("")。
	// Fiber v2 默认非严格路由下，空前缀分组会与兄弟分组产生前缀歧义 ——
	// 曾导致 /admin/login 被误套上 requireUser 而无法登录。
	// 每个需要认证的路径前缀挂一次 requireUser，一一对应，不做嵌套。

	// ---- 认证入口 ----
	//
	// 限流挂在**未认证**这一侧：这三个端点都不需要令牌，
	// 所以只能按来源 IP 计。理由与额度见 middleware.go 的 perIPLimiter。
	authAPI := v1.Group("/auth")
	// R72 全局层挂在 per-IP **之后**：窄层先拦单源，全局层只统计过了窄层的
	// 请求，单点滥用不至于吃完全站共享预算。阈值依据见 middleware.go。
	authAPI.Post("/guest", perIPLimiter("guest", guestLoginLimit),
		globalLimiter("auth_guest", globalAuthGuestLimit), s.guestLogin)
	authAPI.Post("/wechat", perIPLimiter("wechat", guestLoginLimit),
		globalLimiter("auth_wechat", globalAuthGuestLimit), s.wechatLogin)
	authAPI.Post("/refresh", perIPLimiter("refresh", refreshLimit), s.refresh)
	// 玩家账号登录（用户名 + 密码）。
	//
	// ⚠️ 限流比游客建号严得多：这个端点做 bcrypt（cost 10，单次 50~100ms
	// 纯 CPU），而且**测试环境的共享账号口令与运营超管相同** ——
	// 它同时是超管口令的爆破面。理由与额度见 middleware.go 的 playerLoginLimit。
	authAPI.Post("/login", perIPLimiter("playerlogin", playerLoginLimit),
		globalLimiter("auth_login", globalAuthLoginLimit), s.playerLogin)

	v1.Get("/config", s.getConfig)
	v1.Get("/leaderboard", s.leaderboard)
	// 公告（玩家侧，2026-10-23）。
	//
	// ⚠️ 这条路由此前**不存在** —— `announcements` 表、后台的增删查全都有，
	// 唯独玩家端没有任何读入口。也就是说运营发的公告**只有运营自己看得见**。
	//
	// 不挂 `requireUser`：公告是公开内容，且首页首屏在登录完成前就要能显示它。
	// 与 `/config`、`/leaderboard` 同级。
	v1.Get("/announcements", s.announcements)

	// R14：权威一键替换建议。游客也要拿到诚实空态而不是 401 中断页面，
	// 因此挂在 /me 路径下但只做可选鉴权；id/replace 仍完全由服务端裁决。
	v1.Get("/me/advice/action", optionalUser(s.Svc), s.meAdviceAction)

	// C13 埋点批量上报：鉴权 + 按用户限流，容量上限在 service 二次校验。
	events := v1.Group("/events", requireUser(s.Svc))
	events.Post("/batch", authRateLimit("telemetry_batch", economyWriteLimit), s.telemetryEventsPost)

	// t386 分享码最小闭环：服务端确定性分享码（生成 + 解析），挂 requireUser。
	// 不承诺微信侧能力、不含任何分享奖励；签名密钥从 env 注入，缺失时 fail-loud。
	share := v1.Group("/share", requireUser(s.Svc))
	share.Get("/card/:levelID", s.shareCardGet)
	share.Post("/resolve", s.shareResolvePost)

	// C15 邮件闭环：全部挂 requireUser，领取按 economyWriteLimit 限流。
	mailAPI := v1.Group("/mail", requireUser(s.Svc))
	mailAPI.Get("/", s.listMails)
	mailAPI.Post("/:id/claim", authRateLimit("mail_claim", economyWriteLimit), s.claimMail)

	me := v1.Group("/me", requireUser(s.Svc))
	me.Get("/", s.me)
	// R6 §1E：真实数据驱动的个性化推荐（用户侧），沿用同一登录态。
	me.Get("/recommendations", s.meRecommendations)
	// R7 缺口3：推荐落地收益预估（只读，参数 kind/id/replace 缺一不可）。
	me.Get("/recommendations/impact", s.meRecommendationImpact)
	// R19 玩家反应伤害贡献聚合（辅助分析，非权威结算凭据）。
	me.Get("/reaction-damage-impact", s.meReactionDamageImpact)
	// R20 战斗效率趋势（辅助诊断，30 天 battle_records 全量聚合）。
	me.Get("/battle-efficiency", s.meBattleEfficiency)
	// R21 玩家卡点教练（近 30 天跨局诊断，辅助非权威）。
	me.Get("/level-coach", s.meLevelCoach)
	// 出战技能配置。必须在服务端持久化 —— 槽位参与回放哈希计算，
	// 放在前端存的话重放方拿不到同一份槽位，I-6 直接失效。
	me.Get("/loadout", s.getLoadout)
	me.Put("/loadout", authRateLimit("loadout", economyWriteLimit), s.saveLoadout)
	//
	// 2026-10-21（P4-1）：装备的**获取与装配**入口。
	//
	// 此前装备的数值有效果（base_armor / base_bonus_pct 会被读进攻方），
	// 但既没有获取途径、也没有装配入口 —— 18 件目录里 16 件玩家拿不到，
	// 而且拿到的 2 件也不能换。于是「装备」在玩法上等于不存在，
	// 而界面上还摆着 18 件装备的目录。
	me.Get("/equipment", s.getEquipment)
	// 整组替换（不是「装一件/卸一件」两个增量端点）——
	// 增量端点会留下「同部位两件都 equipped」的中间态。
	me.Put("/equipment", authRateLimit("equip", economyWriteLimit), s.saveEquipment)
	// 各关历史最好星级（level_stars 的 GREATEST）。选关页的星数/「已通关」
	// 以此为准 —— 服务端没这个读端点的话，客户端的星图永远空白。
	me.Get("/stars", s.myStars)
	// 我的排名（2026-10-23）。
	//
	// `GET /leaderboard` 只回前 N 条，而客户端只能在**这 N 条里**高亮自己。
	// 未进前 N 的玩家在榜上找不到自己，也不知道总共有多少人。
	// 独立端点而不是给公开榜单加可选鉴权 —— 理由见 service.MyRank 的注释。
	me.Get("/rank", s.myRank)
	// 技能升级：消耗金币把一个已拥有技能升一级。
	//
	// ⚠️ 挂在 /me 组下（带 requireUser），因为它要花**玩家自己的**钱。
	// 若挂在 v1 根下，任何人都能替别人花钱/给别人升级 ——
	// 鉴权不是这个端点的细节，是它的全部意义。
	me.Post("/skills/:id/upgrade", authRateLimit("skillupgrade", economyWriteLimit), s.upgradeSkill)
	// 技能熔炼：把两个已拥有的材料技能熔炼成高阶技能（发放 18 个合成技能）。
	//
	// ⚠️ 与上面的 `/skills/:id/upgrade` 不冲突：那段是 3 段路径且固定带
	// `/upgrade` 后缀，这段是 2 段 —— 纤维按段数匹配，不会被 `:id` 吃掉。
	//
	// 挂在 /me 组下（带 requireUser）：熔炼消耗的是**玩家自己的**材料。
	me.Post("/skills/synthesize", authRateLimit("skillmerge", economyWriteLimit), s.synthesizeSkill)

	// 第 150 轮：宝石。第 133 轮的权益扫描要求「宝石要有装备/卸下入口」，
	// 那条只覆盖了 equipped_slot；这里补的是**看得见**与**洗得动**。
	// 第 20 轮：佩戴/卸下 —— equipped_slot 的第一个写入方，
	// 商城卖出的宝石从此真正生效（loadGemsAffixRows 的 WHERE 首次非空）。
	me.Get("/gems", s.listGems)
	me.Post("/gems/:id/wash", authRateLimit("gemwash", economyWriteLimit), s.washGem)
	me.Post("/gems/:id/equip", s.equipGem)
	me.Post("/gems/:id/unequip", s.unequipGem)
	// 第 48 轮：L-3 阵型预设。user_presets 表建表以来零代码引用 ——
	// 玩家换构筑每次都要手动重配，多套配装无法一键切换。
	// 服务端保存当前构筑/列表/删除/设当前；应用由客户端消费 slots
	// 后复用既有写端点（loadout/equipment/gems）。
	me.Get("/presets", s.listPresets)
	me.Post("/presets", s.saveCurrentPreset)
	me.Delete("/presets/:id", s.deletePreset)
	me.Post("/presets/:id/current", s.setCurrentPreset)
	// 我的挑战记录（2026-10-30 实质优化第 18 轮）。
	// 玩家此前只能看到最近一次挑战结果，历史记录没有入口。
	me.Get("/challenges", s.myChallengeHistory)
	// 我的防线被挑战记录（2026-10-31 新一轮第 3 轮）。
	// 挑战历史只有挑战者能看，防守方不知道谁攻过自己的防线。
	me.Get("/defense/challenges", s.myDefenseChallenges)
	// 我的战报历史（2026-10-30 实质优化第 19 轮）。
	// 玩家打完关卡后没有任何历史战报入口。
	me.Get("/battles", s.myBattleHistory)
	// 我的战报详情（2026-10-31 新一轮第 10 轮）。
	// 战报列表只有摘要，单局掉落/元素/反应/地形没有查看入口。
	me.Get("/battles/:id", s.myBattleDetail)
	// 我的购买记录（2026-10-30 实质优化第 20 轮）。
	// 玩家每次商城购买都落 user_purchases，但玩家端没有任何入口。
	me.Get("/purchases", s.myPurchases)
	// 我的兑换记录（2026-10-30 实质优化第 21 轮）。
	// 玩家每次兑换都落 redeem_usages，但玩家端没有任何历史入口。
	me.Get("/redemptions", s.myRedemptions)
	// 我的支付订单（2026-10-31 实质优化第 27 轮）。
	// orders 记录支付订单（mock provider），玩家端此前没有任何入口。
	me.Get("/orders", s.myOrders)
	// 离线（挂机）收益（2026-10-31 新一轮第 7 轮）。
	// offline_rewards 表与 OFFLINE_CAP_HOURS 配置存在已久，但始终没有
	// 玩家入口 —— 运维文档明确标注「已解析但当前无离线收益端点消费」。
	// 查询可领金额；领取是经济写操作，走 economyWriteLimit 限流。
	me.Get("/offline-reward", s.offlineReward)
	me.Post("/offline-reward/claim", authRateLimit("offlinereward", economyWriteLimit), s.claimOfflineReward)

	wallet := v1.Group("/wallet", requireUser(s.Svc))
	wallet.Get("/", s.wallet)

	levels := v1.Group("/levels", requireUser(s.Svc))
	levels.Get("/:id", s.getLevel)

	battle := v1.Group("/battle", requireUser(s.Svc))
	battle.Post("/token", authRateLimit("battletoken", battleTokenLimit), s.startBattle)
	// 结算与验真是**写放大**路径：每次调用都无条件落库一行，
	// 且没有幂等键挡住重复（实测同一场战报重复验真 200 次 → 200 行）。
	// 额度与理由见 middleware.go 的 authRateLimit。
	battle.Post("/settle", authRateLimit("settle", settleLimit),
		globalLimiter("settle", globalSettleLimit), s.settleBattle)
	battle.Post("/verify", authRateLimit("verify", verifyLimit), s.verifyReplay)
	// 2026-10-21（P4-5）：放弃战斗并退回开战时扣掉的资源。
	battle.Post("/abandon", authRateLimit("battleabandon", economyWriteLimit), s.abandonBattle)
	battle.Get("/:id/replay", s.getReplay)

	mastery := v1.Group("/mastery", requireUser(s.Svc))
	mastery.Get("/", s.getMastery)
	mastery.Post("/allocate", authRateLimit("masteryalloc", economyWriteLimit), s.allocateMastery)
	// 重铸专精：消耗 1 件 mastery_reset 道具，清空已点亮节点。
	// 挂在 /mastery 组（带 requireUser），因为要消耗**玩家自己的**道具。
	mastery.Post("/reset", authRateLimit("masteryreset", economyWriteLimit), s.resetMastery)

	tasks := v1.Group("/tasks", requireUser(s.Svc))
	tasks.Get("/", s.tasks)
	tasks.Post("/:id/claim", authRateLimit("taskclaim", economyWriteLimit), s.claimTask)

	shop := v1.Group("/shop", requireUser(s.Svc))
	shop.Get("/", s.shop)
	shop.Post("/:id/buy", authRateLimit("shopbuy", economyWriteLimit), s.buy)

	signin := v1.Group("/signin", requireUser(s.Svc))
	signin.Post("/", authRateLimit("signin", economyWriteLimit), s.signIn)
	// 第 135 轮：七日签到奖励表的权威来源。客户端预览改读它，不再本地硬编码。
	signin.Get("/calendar", s.signinCalendar)
	// 第 141 轮：玩家签到状态（已签天数 / 今日可否签）——签到页初始展示。
	signin.Get("/status", s.signInStatus)

	// 登出：吊销**该用户全部** refresh token。
	//
	// ⚠️ 本轮（审计轮）之前**没有登出端点**，后果是具体的：
	//
	//   - 玩家手机丢了 / 令牌被 XSS 读走 → **没有任何办法**切断会话。
	//     唯一能批量吊销 refresh token 的路径是「封禁」（AdminSetUserStatus），
	//     而那会把正常玩家也一起踢下线。
	//   - access token（默认 2h）在 TTL 内本来就没法单条吊销，
	//     但 refresh token 是**长期**的（默认 30 天）—— 那才是真正要切断的。
	//
	// 为什么吊销**全部**而不是「只吊销本次这一条」：
	// 客户端把令牌存在本地，登出的语义是「这个设备/这个人我不信任了」。
	// 若只吊销一条，被盗的那条依然有效 30 天。
	// 全部吊销的代价最坏是「重登一次」，而那正是登出的含义。
	//
	// 不限流：登出的作用恰恰是「出事时立刻切断」，限流会让受害者
	// 在最需要它的时候被拒。
	me.Post("/logout", s.logout)

	// 玩家修改密码（2026-10-30 实质优化第 7 轮）。
	//
	// 此前玩家账号**只有引导创建、没有改密入口** —— 共享测试账号的口令
	// 只能靠改环境变量重启来轮换。这个端点让玩家自己改：
	// 验证原密码 → 更新 password_hash → 吊销全部 refresh token。
	//
	// 限流：改密码是口令爆破面（拿到 access token 后可以无限试旧密码），
	// 额度与理由见 middleware.go 的 passwordChangeLimit。
	me.Post("/password", authRateLimit("password_change", passwordChangeLimit), s.changePassword)

	// 游客账号转正（2026-10-30 实质优化第 8 轮）。
	//
	// 游客号的全部数据只靠 localStorage 里的一枚 guest_token 保护 ——
	// 清缓存 / 换设备就永久丢失。这个端点让游客设置「用户名 + 密码」，
	// 之后可以在任何设备登录回同一个号。
	//
	// 限流：注册面防刷（防止脚本批量占用户名 / 枚举可用用户名），
	// 额度与理由见 middleware.go 的 accountUpgradeLimit。
	me.Post("/upgrade", authRateLimit("account_upgrade", accountUpgradeLimit), s.upgradeGuestAccount)

	// 玩家修改昵称（2026-10-30 实质优化第 9 轮）。
	//
	// 昵称只在登录/引导时设置一次，之后**永远改不了** —— 排行榜、防线、
	// 战报上显示的都是那个默认名（游客是「user#xxx」，账号是用户名）。
	// 这里补上改名入口：`PUT /me/nickname`，上限 MaxNicknameLen=64。
	//
	// 限流：昵称会进所有列表响应且被广泛读取，频繁改名可用来刷存在感，
	// 额度与理由见 middleware.go 的 nicknameChangeLimit。
	me.Put("/nickname", authRateLimit("nickname_change", nicknameChangeLimit), s.updateNickname)

	// 兑换码既按 IP 也按身份限：IP 额度挡单点爆破，
	// 身份额度挡「同一个号换 IP 继续试」。
	redeem := v1.Group("/redeem", requireUser(s.Svc))
	redeem.Post("/", perIPLimiter("redeem", redeemLimit), authRateLimit("redeem", perUserRedeem),
		globalLimiter("redeem", globalRedeemLimit), s.redeem)

	diagnose := v1.Group("/diagnose", requireUser(s.Svc))
	diagnose.Get("/", s.diagnose)

	defenses := v1.Group("/defenses", requireUser(s.Svc))
	defenses.Get("/", s.listDefenses)
	defenses.Post("/save", authRateLimit("savedefense", economyWriteLimit), s.saveDefense)
	// 删除自己的防线（2026-10-31 实质优化第 32 轮）：
	// 玩家不想被挑战时此前没有任何办法清空防线。
	defenses.Delete("/", s.deleteMyDefense)
	defenses.Post("/:id/challenge", authRateLimit("challenge", economyWriteLimit), s.challengeDefense)

	// ---- 管理端 ----
	adminLogin := v1.Group("/admin")
	// ⚠️ 这是全站**最贵的一次未认证请求**：bcrypt cost 10，
	// 单次比对约 50~100ms 纯 CPU。无限流时，未认证攻击者打满并发
	// 就能让正常运营完全登不进后台，同时顺便无限次口令喷洒。
	// 额度 5/分钟对个位数运营者有极大余量，对喷洒器是 7200 次/天的天花板。
	adminLogin.Post("/login", perIPLimiter("adminlogin", adminLoginLimit), s.adminLogin) // 公开

	adm := v1.Group("/admin", requireAdmin(s.Svc))
	// 第 155 轮：后台登出（吊销全部会话）。刻意不挂 requireWritable ——
	// 会话生命周期不是数据写；readonly_guard_test.go 里的 AST 守卫
	// 有且仅有这一条带注释的豁免。
	adm.Post("/logout", s.adminLogout)
	adm.Get("/me", s.adminMe)
	adm.Get("/dashboard", s.adminDashboard)
	// C13 留存 cohort：首访日 D1/D7（只读聚合，readonly 角色也可看）。
	adm.Get("/retention", s.adminRetention)
	// R18：反应伤害贡献聚合（辅助分析，管理员鉴权；次数权威仍看 dashboard）。
	adm.Get("/reaction-damage-impact", s.adminReactionDamageImpact)
	// R20 全平台战斗效率趋势（与 me 端点同口径）。
	adm.Get("/battle-efficiency", s.adminBattleEfficiency)
	// R6 §1E：管理侧聚合洞察；读端点，readonly 角色也允许查看。
	adm.Get("/recommendations/:scope", s.adminRecommendations)
	adm.Get("/levels", s.adminLevels)
	adm.Get("/levels/:id/waves", s.adminLevelWaves)
	// 第 127 轮：写操作挂 requireWritable —— readonly 账号 403，
	// 读端点（上方 GET）对 readonly 保持放行。
	adm.Put("/levels/:id", requireWritable(), s.adminUpdateLevel)
	adm.Put("/levels/:id/waves", requireWritable(), s.adminUpdateLevelWaves)
	// 单关重建：用生成器覆盖该关波次（整关替换的「恢复默认」入口）。
	adm.Post("/levels/:id/waves/rebuild", requireWritable(), s.adminRebuildLevelWaves)
	adm.Post("/levels/regenerate", requireWritable(), s.adminRegenerateLevels)
	adm.Get("/skills", s.adminSkills)
	adm.Put("/skills/:id", requireWritable(), s.adminUpdateSkill)
	adm.Get("/equipment", s.adminEquipment)
	adm.Get("/reactions", s.adminReactions)
	adm.Get("/users", s.adminUsers)
	// ⚠️ 必须注册在 `/users/:id` **之前**：否则 `GET /users/export`
	// 会被 `:id` 参数匹配吞掉（export 当 id 解析 → 400）。
	// 导出是读操作，readonly 角色可访问。
	adm.Get("/users/export", s.withExportSlot(s.adminExportUsers))
	adm.Post("/users/:id/ban", requireWritable(), s.adminBanUser)
	// 2026-10-21（P5-7）：玩家详情（只读）。
	adm.Get("/users/:id", s.adminUserDetail)
	// 单用户钱包流水导出（2026-11-01 新一轮第 82 轮）：读操作，readonly 可访问。
	adm.Get("/users/:id/flows/export", s.withExportSlot(s.adminExportUserFlows))
	adm.Post("/users/:id/unban", requireWritable(), s.adminUnbanUser)
	adm.Post("/users/:id/grant", requireWritable(), s.adminGrantUser)
	// 后台重置玩家密码（2026-10-30 实质优化第 11 轮）。
	// 玩家侧已有改密/转正，但运营缺少兜底：账号遗忘 / 被盗需要强制
	// 轮换时只能封禁或改环境变量重启。重置会吊销该账号全部会话。
	adm.Post("/users/:id/reset-password", requireWritable(), s.adminResetPlayerPassword)
	adm.Get("/battles", s.adminBattles)
	// ⚠️ 必须注册在 `/battles/:id` **之前**：否则 `GET /battles/export`
	// 会被 `:id` 参数匹配吞掉。导出是读操作，readonly 角色可访问。
	adm.Get("/battles/export", s.withExportSlot(s.adminExportBattles))
	adm.Get("/battles/:id", s.adminBattleDetail)
	adm.Post("/battles/:id/verify", requireWritable(), s.adminVerifyBattle)
	// 结算重算审计（R1）。两个端点成对：列表看单条，stats 看分布与闸门状态。
	// ⚠️ /stats 必须挂在 /recomputes 之后且**不是** `/recomputes/:id` ——
	//   后者一旦存在就会把 /stats 当成 id 匹配掉。
	adm.Get("/recomputes", s.adminRecomputes)
	adm.Get("/recomputes/stats", s.adminRecomputeStats)
	// 重算台账 CSV 导出（2026-11-01 新一轮第 45 轮）：读操作，readonly 可访问。
	adm.Get("/recomputes/export", s.withExportSlot(s.adminExportRecomputes))
	// 2026-10-21（P3-3）：档位可读可改。
	adm.Get("/recomputes/mode", s.adminRecomputeMode)
	// 切档是**写操作**，而且是「关掉反作弊校验」那种写 ——
	// readonly 账号绝不能做（它会 403，而不是被静默地切成功）。
	adm.Put("/recomputes/mode", requireWritable(), s.adminSetRecomputeMode)
	adm.Get("/defenses", s.adminDefenses)
	// 防线挑战记录（2026-10-31 新一轮第 30 轮）：
	// 运营此前只能看到防线胜负计数，无法查看挑战明细。
	adm.Get("/defense-challenges", s.adminDefenseChallenges)
	// 防线挑战记录 CSV 导出（2026-10-31 新一轮第 32 轮）：读操作，readonly 可访问。
	adm.Get("/defense-challenges/export", s.withExportSlot(s.adminExportDefenseChallenges))
	// 删除玩家防线（2026-10-31 实质优化第 26 轮）：
	// 违规防线名运营此前只能看到、无法处理。
	adm.Delete("/defenses/:id", requireWritable(), s.adminDeleteDefense)
	adm.Get("/economy", s.adminEconomy)
	// 订单明细（2026-10-31 实质优化第 33 轮）：
	// 后台此前只有订单计数，没有明细可查。
	adm.Get("/orders", s.adminOrders)
	// 订单 CSV 导出（2026-11-01 新一轮第 40 轮）：读操作，readonly 可访问。
	adm.Get("/orders/export", s.withExportSlot(s.adminExportOrders))
	// 批量重排（t68）：必须注册在 /shop/:id 之前，否则 "reorder" 会被当成 :id。
	adm.Put("/shop/reorder", requireWritable(), s.adminReorderShop)
	adm.Put("/shop/:id", requireWritable(), s.adminUpdateShop)
	// 赛季框架（t369）：列表只读，启停/改期是写操作（readonly 账号 403）。
	adm.Get("/seasons", s.adminSeasons)
	adm.Put("/seasons/:id", requireWritable(), s.adminUpdateSeason)
	adm.Get("/announcements", s.adminAnnouncements)
	// 公告 CSV 导出（2026-10-31 实质优化第 38 轮）：读操作，readonly 可访问。
	adm.Get("/announcements/export", s.withExportSlot(s.adminExportAnnouncements))
	adm.Post("/announcements", requireWritable(), s.adminCreateAnnouncement)
	// 公告编辑/删除（2026-10-31 实质优化第 23 轮）：
	// 此前只有创建/列表，发错内容无法修改、发错发布状态无法撤回。
	adm.Put("/announcements/:id", requireWritable(), s.adminUpdateAnnouncement)
	adm.Delete("/announcements/:id", requireWritable(), s.adminDeleteAnnouncement)
	adm.Get("/redeem-codes", s.adminRedeemCodes)
	// 兑换码使用记录（2026-10-31 新一轮第 17 轮）：
	// 运营发码后此前无法查看「谁用了 / 奖励是什么」。
	adm.Get("/redeem-usages", s.adminRedeemUsages)
	// 兑换码使用记录 CSV 导出（2026-10-31 新一轮第 34 轮）：读操作，readonly 可访问。
	adm.Get("/redeem-usages/export", s.withExportSlot(s.adminExportRedeemUsages))
	// 兑换码 CSV 导出（2026-10-31 实质优化第 37 轮）：读操作，readonly 可访问。
	adm.Get("/redeem-codes/export", s.withExportSlot(s.adminExportRedeemCodes))
	adm.Post("/redeem-codes", requireWritable(), s.adminCreateRedeemCode)
	// 兑换码批量生成（2026-11-01 新一轮第 57 轮）：一次生成多个随机码。
	adm.Post("/redeem-codes/batch", requireWritable(), s.adminCreateRedeemCodesBatch)
	// 兑换码启用/禁用（2026-10-31 实质优化第 24 轮）：
	// 运营创建错误码后此前无法停用（只能等过期）。
	adm.Put("/redeem-codes/:id/enabled", requireWritable(), s.adminSetRedeemCodeEnabled)
	// 兑换码编辑（2026-10-31 实质优化第 25 轮）：
	// 改奖励/次数/过期时间此前只能停用后重建（码会变，已分享的全作废）。
	adm.Put("/redeem-codes/:id", requireWritable(), s.adminUpdateRedeemCode)
	adm.Get("/audit-logs", s.adminAuditLogs)
	// R78：一致性对账（只读）。把「同一份事实写两遍」的机制（增量表/流水账本/
	// 兑换计数/token 消耗）逐项与直接聚合对在一起；全绿证明无漂移，
	// 有差异精确到键。1M 规模实测秒级（见 service/reconcile.go 注释）。
	adm.Get("/reconcile", s.adminReconcile)
	// 审计日志导出（2026-10-30 实质优化第 15 轮）：合规归档，读操作。
	adm.Get("/audit-logs/export", s.withExportSlot(s.adminExportAuditLogs))
}

// --- 基础 ---

func (s *Server) healthz(c fiber.Ctx) error {
	return c.JSON(fiber.Map{"ok": true, "time": time.Now()})
}

func (s *Server) readyz(c fiber.Ctx) error {
	if err := s.Svc.DB.Ping(c.RequestCtx()); err != nil {
		return httperr.New(fiber.StatusServiceUnavailable, httperr.CodeDBUnavailable, "数据库不可用")
	}
	return c.JSON(fiber.Map{"ok": true, "db": "up"})
}

// --- 玩家端处理器 ---

func (s *Server) guestLogin(c fiber.Ctx) error {
	// ⚠️ 开关打开时**连游客建号都不许**。
	//
	// 只在客户端挡（弹登录页）是不够的：浏览器里缓存着旧 bundle 的
	// 测试者仍会调到这个端点，于是「每个浏览器一个号、测试数据散在各处」
	// 这个老问题会在**看起来已经修好**之后继续存在。
	//
	// 403 + 明确的 code=login_required：客户端据此跳登录页，
	// 而不是把「登录失败」显示成一句看不懂的报错。
	if s.Svc.Cfg().PlayerLoginRequired {
		return httperr.New(fiber.StatusForbidden, httperr.CodeLoginRequired,
			"本环境要求账号登录，请使用账号密码登录")
	}
	var body struct {
		GuestToken string `json:"guest_token"`
		Nickname   string `json:"nickname"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	tp, err := s.Svc.GuestLogin(c.RequestCtx(), body.GuestToken, body.Nickname)
	if err != nil {
		return err
	}
	return c.JSON(tp)
}

// playerLogin 玩家账号登录（用户名 + 密码）。
//
// 与游客登录的差别只在凭据：这里走 `users.username` + `users.password_hash`，
// 而游客登录走 `users.guest_token`（一枚客户端持有的随机串）。
// 两者拿到的是同一种令牌（kind=user），权限面完全一样。
func (s *Server) playerLogin(c fiber.Ctx) error {
	var body struct {
		Username string `json:"username"`
		Password string `json:"password"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	tp, err := s.Svc.Login(c.RequestCtx(), body.Username, body.Password)
	if err != nil {
		return err
	}
	return c.JSON(tp)
}

func (s *Server) wechatLogin(c fiber.Ctx) error {
	var body struct {
		Code string `json:"code"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	tp, err := s.Svc.WechatLogin(c.RequestCtx(), body.Code)
	if err != nil {
		return err
	}
	return c.JSON(tp)
}

func (s *Server) refresh(c fiber.Ctx) error {
	var body struct {
		RefreshToken string `json:"refresh_token"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	tp, err := s.Svc.Refresh(c.RequestCtx(), body.RefreshToken)
	if err != nil {
		return err
	}
	return c.JSON(tp)
}

func (s *Server) me(c fiber.Ctx) error {
	userID := userIDFrom(c)
	// 2026-10-31（新一轮第 1 轮 / 第 13 轮）：`/me` 是最热端点之一（每次
	// 冷启动必拉）。构筑快照一趟查 6 张表；MyAccount 不依赖 build，与它
	// 同步启动。第 7 轮：max_stage 与构筑点数同在 loadBuildParts 那趟
	// user_progress 查询里，随快照带出（LoadMeProfile 内部编排）——
	// 删掉独立的 LoadMaxStage 往返，/me 的 user_progress 往返从 3 次
	// （build + maxStage + 评分点数）降为 1 次。第 142 轮的语义不变：
	// max_stage 仍是「玩家进度」的服务端权威来源。
	ctx := c.RequestCtx()
	var (
		build    map[string]any
		rating   domain.BuildRating
		maxStage int
		account  service.User
		errProf  error
		errAcct  error
	)
	var wg sync.WaitGroup
	wg.Add(2)
	go func() {
		defer wg.Done()
		errProf = runRecovered("me.profile", func() error {
			var err error
			build, rating, maxStage, err = s.Svc.LoadMeProfile(ctx, userID)
			return err
		})
	}()
	go func() {
		defer wg.Done()
		// 2026-10-31（实质优化第 34 轮）：账号信息（注册时间/最后登录）。
		errAcct = runRecovered("me.account", func() error {
			var err error
			account, err = s.Svc.MyAccount(ctx, userID)
			return err
		})
	}()
	wg.Wait()
	if errProf != nil {
		return errProf
	}
	if errAcct != nil {
		return errAcct
	}
	return c.JSON(fiber.Map{
		"user_id":      userID,
		"build":        build,
		"build_rating": rating,
		"power":        s.Svc.ComputePowerFor(build),
		"max_stage":    maxStage,
		"account":      account,
	})
}

// logout 吊销该账号的全部 refresh token，并**轮换**游客凭证。
//
// ⚠️ 客户端必须把响应里的 `guest_token` 存下来：旧凭证已作废，
//
//	不存的话下一次冷启动会建出一个**新号**，玩家的进度看起来凭空消失。
func (s *Server) logout(c fiber.Ctx) error {
	res, err := s.Svc.Logout(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(res)
}

// changePassword 修改当前玩家的账号密码。
//
// 成功响应带上被吊销的 refresh token 条数（`revoked`），
// 客户端可用它判断「是否需要主动引导重新登录」。
func (s *Server) changePassword(c fiber.Ctx) error {
	var body struct {
		OldPassword string `json:"old_password"`
		NewPassword string `json:"new_password"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	revoked, err := s.Svc.ChangePassword(c.RequestCtx(), userIDFrom(c), body.OldPassword, body.NewPassword)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"revoked": revoked})
}

// upgradeGuestAccount 把当前游客账号升级为「用户名 + 密码」账号。
func (s *Server) upgradeGuestAccount(c fiber.Ctx) error {
	var body struct {
		Username string `json:"username"`
		Password string `json:"password"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if err := s.Svc.UpgradeGuestAccount(c.RequestCtx(), userIDFrom(c), body.Username, body.Password); err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{
		"ok":           true,
		"power_before": nil,
		"power_after":  nil,
		"power_method": "not_applicable",
		"power_snapshot": fiber.Map{
			"applicable": false,
			"before":     nil,
			"after":      nil,
			"note":       "游客转正只改账号凭据，不改变技能与专精构筑，战力不适用",
		},
	}))
}

// updateNickname 修改当前玩家的昵称。
func (s *Server) updateNickname(c fiber.Ctx) error {
	var body struct {
		Nickname string `json:"nickname"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if err := s.Svc.UpdateNickname(c.RequestCtx(), userIDFrom(c), body.Nickname); err != nil {
		return err
	}
	return c.JSON(fiber.Map{"ok": true})
}

// getLoadout 返回当前出战槽位。
func (s *Server) getLoadout(c fiber.Ctx) error {
	uid := userIDFrom(c)
	active, err := s.Svc.ActiveSlotsFor(c.RequestCtx(), uid)
	if err != nil {
		return err
	}
	ids, err := s.Svc.Loadout(c.RequestCtx(), uid)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"skill_ids": ids, "active_slots": active}))
}

// saveLoadout 保存出战技能配置。
func (s *Server) saveLoadout(c fiber.Ctx) error {
	var in service.SaveLoadoutInput
	if err := c.Bind().Body(&in); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	uid := userIDFrom(c)
	active, err := s.Svc.ActiveSlotsFor(c.RequestCtx(), uid)
	if err != nil {
		return err
	}
	ids, err := s.Svc.SaveLoadout(c.RequestCtx(), uid, in)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"skill_ids": ids, "active_slots": active}))
}

// myStars 返回玩家各关历史最好星级，形状 { "stars": { "<关卡ID>": 星数 } }。
// 从未结算的关卡不出现在 map 里 —— 客户端按缺省 0 处理，而不是服务端补 0。
func (s *Server) myStars(c fiber.Ctx) error {
	stars, err := s.Svc.LevelStars(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"stars": stars}))
}

// 失败一律走 `failErr`，由它把 service 的哨兵错误翻成合适的 HTTP 码
// （余额不足 / 未拥有 / 已满级 → 400，不泄漏「该技能存在但你没拥有」）。
func (s *Server) upgradeSkill(c fiber.Ctx) error {
	id, err := strconv.Atoi(c.Params("id"))
	if err != nil || id <= 0 || id > math.MaxInt32 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "技能 id 必须是正整数")
	}
	uid := userIDFrom(c)
	// 幂等路径：同一用户动作的重试（网络重试/401 刷新后重发）复用同一 key，
	// 只执行一次；无 key 走下面的老路径（老客户端零影响）。
	if key, kerr := idemKey(c); kerr != nil {
		return kerr
	} else if key != "" {
		// 指纹含 path 里的技能 id（不在 body 里），否则同 key 换技能会被重放旧响应。
		fingerprint := append([]byte(c.Params("id")+"|"), c.Body()...)
		bodyBytes, replayed, err := s.Svc.UpgradeSkillIdem(c.RequestCtx(), uid, int64(id),
			key, service.HashRequestBody(fingerprint))
		if err != nil {
			return err
		}
		return sendIdempotent(c, bodyBytes, replayed)
	}
	beforeBuild, _, _, err := s.Svc.LoadMeProfile(c.RequestCtx(), uid)
	if err != nil {
		return err
	}
	beforePower := s.Svc.ComputePowerFor(beforeBuild)
	level, err := s.Svc.UpgradeSkill(c.RequestCtx(), uid, int64(id))
	if err != nil {
		return err
	}
	// 升级只改一个技能的 level（+钱包），构筑其余战力输入在单次请求内不变，
	// 因此在升级前快照上覆盖该 level 即可得到与「再查一次构筑」相同的战力，
	// 省掉一趟六表查询。before/after 同源快照也更自洽（见 t538 note）。
	afterPower := service.ComputePowerAfterSkillUpgrade(beforeBuild, int64(id), level)
	// 余额一并回给客户端：升级必然花钱，让前端再发一次 /wallet 才能刷新余额
	// 是个可避免的竞态（玩家连点两次会看到中间态）。
	// 这里的钱包必须在 UpgradeSkill 之后读（扣费已入账），不能复用升级前的值；
	// uid 则直接复用上面已经取过的那一份，避免同一请求里重复解析 Locals。
	w, err := s.Svc.LoadWallet(c.RequestCtx(), uid)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{
		"skill_id":     id,
		"level":        level,
		"wallet":       w,
		"power_before": beforePower,
		"power_after":  afterPower,
		"power_method": "service.ComputePowerFor(build) / domain.computePower",
		"power_snapshot": fiber.Map{
			"applicable": true,
			"before":     beforePower,
			"after":      afterPower,
			"method":     "service.ComputePowerFor(build) / domain.computePower",
		},
	}))
}

// synthesizeSkill 把两个已拥有的材料技能熔炼成高阶技能（发放 18 个合成技能）。
//
// 请求体：{"a": <技能id>, "b": <技能id>}。顺序无所谓（service 用 LEAST/GREATEST
// 抹平，(a,b) 与 (b,a) 命中同一配方）。
// 失败一律走 `failErr`（未配方/未达等级/材料不全/已拥有产物 → 400，不泄漏配方细节）。
func (s *Server) synthesizeSkill(c fiber.Ctx) error {
	var in struct {
		A int64 `json:"a"`
		B int64 `json:"b"`
	}
	if err := c.Bind().Body(&in); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "熔炼请求体需为 {\"a\":int,\"b\":int}")
	}
	// 幂等路径：body 已含 a/b，直接 hash 原始请求体即可区分不同熔炼。
	if key, kerr := idemKey(c); kerr != nil {
		return kerr
	} else if key != "" {
		bodyBytes, replayed, err := s.Svc.SynthesizeSkillsIdem(c.RequestCtx(), userIDFrom(c), in.A, in.B,
			key, service.HashRequestBody(c.Body()))
		if err != nil {
			return err
		}
		return sendIdempotent(c, bodyBytes, replayed)
	}
	output, err := s.Svc.SynthesizeSkills(c.RequestCtx(), userIDFrom(c), in.A, in.B)
	if err != nil {
		return err
	}
	// 熔炼会删材料并改槽位，build 快照立即失效 —— 一并回给前端，
	// 避免它拿着旧 build 又发一次 /me 看到中间态。
	build, err := s.Svc.LoadBuildSnapshot(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"output": output, "build": build}))
}

func (s *Server) wallet(c fiber.Ctx) error {
	w, err := s.Svc.LoadWallet(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(w))
}

// getConfig 下发全量配置，支持按 version 做条件请求。
//
// `?if_version=<客户端已有的 version>`：内容没变时只回 304（零载荷）。
//
// ## 为什么用查询参数而不是 `If-None-Match` / ETag
//
// 两条都是真实原因，不是风格偏好：
//
//  1. **自定义请求头会触发 CORS 预检**。H5 端的 cors 中间件目前只放行
//     `Content-Type,Authorization`；加一个头就得同步改预检白名单，
//     而忘改的症状是「整批请求发不出去」，很难和网络故障区分。
//  2. **ETag 会让浏览器自作主张缓存**。响应一旦带上 ETag，
//     H5 的 XHR 会拿到浏览器缓存里的旧响应体 ——
//     里面的 `server_time` 是上一次拉取时的时间，
//     而 `estimateServerNowMs()` 会把它当成「服务端当前时间」。
//     不设 ETag 则两端行为一致：每次都真的走到服务端，
//     由 `if_version` 显式决定要不要载荷。
//
// ⚠️ 用 304 而不是 204：304 在 HTTP 语义里就是「条件 GET 未修改」，
// 客户端一眼能看懂，也和浏览器/中间件的既有约定相容。
func (s *Server) getConfig(c fiber.Ctx) error {
	// 第 11 轮：167KB 的响应体改为**缓存序列化字节**（ConfigJSON 在
	// server_time 值处切分拼接），每请求不再重编全量配置。
	// 字节与 json.Marshal(LoadGameConfig()) 逐位一致（守卫测试钉住）。
	if v := strings.TrimSpace(c.Query("if_version")); v != "" && v == s.Svc.ConfigVersion(c.Context()) {
		// 不写响应体。fiber 的 304 会自带 Content-Length: 0。
		return c.Status(fiber.StatusNotModified).Send(nil)
	}
	body, err := s.Svc.ConfigJSON(c.Context())
	if err != nil {
		return err
	}
	c.Response().SetBodyRaw(body)
	c.Response().Header.SetContentType("application/json")
	return nil
}

func (s *Server) getLevel(c fiber.Ctx) error {
	id, err := strconv.Atoi(c.Params("id"))
	if err != nil || id < 1 || id > domain.TotalLevels {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "关卡 ID 非法")
	}
	// D1（2026-12-15 产品拍板 (a) 表权威）：玩家侧关卡详情读 levels/level_waves；
	// 数据源带进程内缓存与读库失败降级，失败时由 service 返回生成器快照。
	//
	// 用 PlayerLevelPlayable：这是「进入」入口，运营停用的关卡返回 404
	// （与开战同一个判据）；结算/放弃读在途的局仍走 PlayerLevel。
	gl, err := s.Svc.PlayerLevelPlayable(c.RequestCtx(), id)
	if err != nil {
		return err
	}
	return c.JSON(gl)
}

func (s *Server) startBattle(c fiber.Ctx) error {
	var body struct {
		LevelID int `json:"level_id"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	resp, err := s.Svc.StartBattle(c.RequestCtx(), userIDFrom(c), body.LevelID)
	if err != nil {
		return err
	}
	return c.JSON(resp)
}

func (s *Server) settleBattle(c fiber.Ctx) error {
	var body struct {
		TokenID int64 `json:"token_id"`
		domain.SettleInput
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if body.TokenID == 0 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "缺少 token_id")
	}
	resp, err := s.Svc.SettleBattle(c.RequestCtx(), userIDFrom(c), body.TokenID, body.SettleInput)
	if err != nil {
		return err
	}
	return c.JSON(resp)
}

// listGems 列出玩家持有的全部宝石实例。
//
// 这是宝石从「库里躺着没人看得见」变成「玩家能看到、能洗」的那一步 ——
// 此前 `user_gems` 只有两处内部读取（计入攻击者），没有任何面向玩家的读取面。
func (s *Server) listGems(c fiber.Ctx) error {
	gems, err := s.Svc.ListGems(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"gems": gems}))
}

// myChallengeHistory 返回当前玩家最近的防线挑战记录。
func (s *Server) myChallengeHistory(c fiber.Ctx) error {
	items, err := s.Svc.MyChallengeHistory(c.RequestCtx(), userIDFrom(c), 20)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

// myDefenseChallenges 返回当前玩家「我的防线被挑战」的历史记录
// （2026-10-31 新一轮第 3 轮）。
func (s *Server) myDefenseChallenges(c fiber.Ctx) error {
	items, err := s.Svc.MyDefenseChallenges(c.RequestCtx(), userIDFrom(c), 20)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

// myBattleHistory 返回当前玩家最近的战斗记录（2026-11-01 新一轮第 55 轮：
// 支持 limit/offset 分页，客户端「加载更多」查看更早的战报）。
func (s *Server) myBattleHistory(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 20)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 结果筛选（2026-11-01 新一轮第 80 轮）：win / lose，空串不过滤。
	// cursor（R131 审计 G3）：可选 keyset 游标（上一页末行 id）；传了就忽略 offset。
	cursor, err := queryInt(c, "cursor", 0)
	if err != nil {
		return err
	}
	page, err := s.Svc.MyBattleHistoryPage(c.RequestCtx(), userIDFrom(c), limit, offset, c.Query("result", ""), int64(cursor))
	if err != nil {
		return err
	}
	var next int64
	if page.HasMore && len(page.Items) > 0 {
		next = page.Items[len(page.Items)-1].ID
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": page.Items, "next_cursor": next}))
}

// myBattleDetail 返回当前玩家单局战报的完整详情
// （2026-10-31 新一轮第 10 轮）。
func (s *Server) myBattleDetail(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "战报 ID 非法")
	}
	detail, err := s.Svc.MyBattleDetail(c.RequestCtx(), userIDFrom(c), id)
	if err != nil {
		return err
	}
	return c.JSON(detail)
}

// myPurchases 返回当前玩家最近的商城购买记录。
func (s *Server) myPurchases(c fiber.Ctx) error {
	items, err := s.Svc.MyPurchases(c.RequestCtx(), userIDFrom(c), 20)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

// myRedemptions 返回当前玩家最近的兑换码使用记录。
func (s *Server) myRedemptions(c fiber.Ctx) error {
	items, err := s.Svc.MyRedemptions(c.RequestCtx(), userIDFrom(c), 20)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

// myOrders 返回当前玩家最近的支付订单。
func (s *Server) myOrders(c fiber.Ctx) error {
	items, err := s.Svc.MyOrders(c.RequestCtx(), userIDFrom(c), 20)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

// offlineReward 返回当前玩家可领取的离线（挂机）收益
// （2026-10-31 新一轮第 7 轮）。
func (s *Server) offlineReward(c fiber.Ctx) error {
	status, err := s.Svc.OfflineRewardStatus(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(status)
}

// claimOfflineReward 领取离线（挂机）收益
// （2026-10-31 新一轮第 7 轮）。
func (s *Server) claimOfflineReward(c fiber.Ctx) error {
	reward, err := s.Svc.ClaimOfflineReward(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(reward)
}

// washGem 消耗 1 枚洗练券，重 roll 这颗宝石的词条（品质不变）。
func (s *Server) washGem(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "宝石 ID 非法")
	}
	// 幂等路径：指纹含 path 里的宝石 id（不在 body 里）。
	if key, kerr := idemKey(c); kerr != nil {
		return kerr
	} else if key != "" {
		fingerprint := append([]byte(c.Params("id")+"|"), c.Body()...)
		bodyBytes, replayed, err := s.Svc.WashGemIdem(c.RequestCtx(), userIDFrom(c), id,
			key, service.HashRequestBody(fingerprint))
		if err != nil {
			return err
		}
		return sendIdempotent(c, bodyBytes, replayed)
	}
	g, err := s.Svc.WashGem(c.RequestCtx(), userIDFrom(c), id)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"gem": g})
}

// equipGem 佩戴一颗宝石（第 20 轮）：写入 equipped_slot，词条即刻进构筑。
// 状态写路径 —— 与 loadout/防线保存同一限流组（挂载处统一配置）。
func (s *Server) equipGem(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "宝石 ID 非法")
	}
	g, err := s.Svc.EquipGem(c.RequestCtx(), userIDFrom(c), id)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"gem": g})
}

// unequipGem 卸下一颗宝石（第 20 轮，幂等）。
func (s *Server) unequipGem(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "宝石 ID 非法")
	}
	g, err := s.Svc.UnequipGem(c.RequestCtx(), userIDFrom(c), id)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"gem": g})
}

// listPresets 返回玩家全部阵型预设（第 48 轮）。
func (s *Server) listPresets(c fiber.Ctx) error {
	presets, err := s.Svc.ListPresets(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"presets": presets})
}

// saveCurrentPreset 把当前构筑固化为预设（第 48 轮）。
func (s *Server) saveCurrentPreset(c fiber.Ctx) error {
	var body struct {
		Name string `json:"name"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	preset, err := s.Svc.SaveCurrentPreset(c.RequestCtx(), userIDFrom(c), body.Name)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"preset": preset})
}

// deletePreset 删除一个预设（第 48 轮，归属校验）。
func (s *Server) deletePreset(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "预设 ID 非法")
	}
	if err := s.Svc.DeletePreset(c.RequestCtx(), userIDFrom(c), id); err != nil {
		return err
	}
	return c.JSON(fiber.Map{"ok": true})
}

// setCurrentPreset 把某预设设为当前（第 48 轮）。
func (s *Server) setCurrentPreset(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "预设 ID 非法")
	}
	preset, err := s.Svc.SetCurrentPreset(c.RequestCtx(), userIDFrom(c), id)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"preset": preset})
}

func (s *Server) getReplay(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "battle id 非法")
	}
	// ⚠️ 第 75 轮：把 caller 传进去做归属校验。
	//
	// 原来只有 battleID，于是任何注册用户都能遍历连续 BIGSERIAL
	// 读到别人的完整构筑快照。详见 service.GetReplay 的注释。
	info, err := s.Svc.GetReplay(c.RequestCtx(), userIDFrom(c), id)
	if err != nil {
		return err
	}
	return c.JSON(info)
}

// abandonBattle 放弃一场未结算的战斗，退回体力（与复活币）。
//
// ⚠️ 2026-10-21（P4-5）：此前**没有放弃路径** ——
// 玩家中途退出，体力已经扣了，却什么都没有发生。
func (s *Server) abandonBattle(c fiber.Ctx) error {
	var body struct {
		TokenID int64 `json:"token_id"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if body.TokenID <= 0 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "token_id 非法")
	}
	refunded, err := s.Svc.AbandonBattle(c.RequestCtx(), userIDFrom(c), body.TokenID)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"refunded_energy": refunded, "abandoned": true})
}

func (s *Server) verifyReplay(c fiber.Ctx) error {
	var body struct {
		BattleID   int64  `json:"battle_id"`
		ReplayHash string `json:"replay_hash"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	res, err := s.Svc.VerifyReplay(c.RequestCtx(), userIDFrom(c), body.BattleID, body.ReplayHash)
	if err != nil {
		return err
	}
	return c.JSON(res)
}

// leaderboardKinds 是全部合法榜单类型 —— 与 `service.Leaderboard` 的
// switch 分支、以及小程序 `pages/rank/rank.vue` 的三个 tab **三方一致**。
//
// ⚠️ 第 104 轮新增。原来 `type` 走 `default:` 分支，
// 于是任何未知 type 都会**静默返回战力榜**，
// 而响应里 `"type"` 仍然**回显那个未知的值**。
//
// 后果：客户端按 type 决定标题与说明
// （`rank.vue` 的 `curDesc` + `formatScore`），
// 于是会在「日榜」这种标题下显示战力榜的数据，
// 且客户端**无法察觉**（响应确认了它请求的类型）。
//
// 这与 `user_id=abc` 是同一类：**把非法输入静默重解释成另一个合法值**。
//
// 三方一致由 `TestLeaderboardKindIsValidated` 的对拍守住。
var leaderboardKinds = map[string]bool{"power": true, "stage": true, "efficiency": true}

func (s *Server) leaderboard(c fiber.Ctx) error {
	//
	// ⚠️⚠️ **不能**写成 `c.Query("type", "power")` 再校验。
	//
	// 实测（探针）：Fiber 的 `c.Query(key, default)` 在**值为空**时
	// 也返回 default —— 它看的是值，不是键在不在：
	//
	//	?type=        → c.Query("type","power") == "power"   ← 空串被吞成默认值
	//	（不传）      → c.Query("type","power") == "power"
	//	?other=1      → c.Query("type","power") == "power"
	//
	// 三种输入三种含义（没传 / 显式传空 / 传了别的键），
	// 而这个 API **把它们压成同一个值**。
	//
	// 我第一版就是这么写的，于是 `?type=` 绕过了校验返回 200 + 战力榜。
	// 只有 `QueryArgs().Has(key)` 能区分「键在不在」——
	// 实测 `?type=` → Has=true，`(不传)` → Has=false。
	//
	// 所以顺序必须是：**先 Has，再取不带默认值的 raw**，最后校验。
	// 这与 `queryInt` 是同一条道理，两处必须一致。
	kind := "power"
	if c.RequestCtx().QueryArgs().Has("type") {
		kind = c.Query("type") // 显式传了 —— 哪怕是空串，也要走下面的校验
	}
	if !leaderboardKinds[kind] {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			"type 只能是 power / stage / efficiency")
	}
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	items, err := s.Svc.Leaderboard(c.RequestCtx(), kind, limit)
	if err != nil {
		return err
	}
	// 回显**规范化之后**的 kind，而不是原样回显请求值 ——
	// 响应里的 type 必须与实际返回的数据是同一件事。
	return c.JSON(fiber.Map{"type": kind, "items": items})
}

// announcements 下发**已发布**的公告（玩家侧）。
//
// limit 走 `queryInt` 而不是 `c.Query("limit", "5")`：
// 后者在 `?limit=` 时会吞掉空串返回默认值，而 `?limit=abc` 会静默变成 0
// —— 与 `leaderboard` 里那段注释是同一条道理，两处必须一致。
// 越界由 service 层夹住（它是展示型端点，传错一个数不该让首屏整块消失）。
func (s *Server) announcements(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 0)
	if err != nil {
		return err
	}
	items, err := s.Svc.ListAnnouncements(c.RequestCtx(), limit)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

// myRank 返回「我在榜上的位置」。
//
// kind 的校验与 `leaderboard` 同口径（先 `Has` 再取 raw 再校验），
// 不能写成 `c.Query("type","power")` —— 那会把 `?type=` 吞成默认值，
// 而「显式传空」与「没传」是两种输入（见 leaderboard 里那段注释）。
func (s *Server) myRank(c fiber.Ctx) error {
	kind := "power"
	if c.RequestCtx().QueryArgs().Has("type") {
		kind = c.Query("type")
	}
	if !leaderboardKinds[kind] {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			"type 只能是 power / stage / efficiency")
	}
	out, err := s.Svc.MyRank(c.RequestCtx(), userIDFrom(c), kind)
	if err != nil {
		return err
	}
	return c.JSON(out)
}

func (s *Server) getMastery(c fiber.Ctx) error {
	pts, nodes, err := s.Svc.LoadMastery(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	// ⚠️ `total_slots` 必须下发，而不只是 `base_slots`。
	//
	// 专精树第 3 层槽 0 是「额外插槽」，每点一个 +1 槽（`MasteryEffect.ExtraSlots`）。
	// 那 8 个节点此前**完全惰性** —— 客户端根本不读 `base_slots`，
	// 而是用编译期常量 `ACTIVE_SLOTS = 4`，
	// 于是玩家花点数点出来的槽位在战斗里不存在。
	//
	// 同时这里补上服务端侧的**槽位校验入口**（loadSkillsAndSlots 用它）：
	// 「客户端能装几个技能」必须由服务端说了算。
	extra, err := s.Svc.ExtraSlots(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(s.masteryState(c, pts, nodes, extra))
}

// masteryState 汇总专精状态。
//
// ⚠️ 2026-10-21（P3-7）：`GET /mastery` 与 `POST /mastery/reset` 的响应
// 形状此前**不一致** —— reset 少了 `families`（专精系定义）。
//
// 后果：客户端重铸专精后如果靠这个响应刷新专精树，就必须**再拉一次**
// `/mastery`；而更糟的是「两个端点形状一样」这个假设一旦被默认，
// 下一个字段加在一边就会静默不同步。
//
// 现在两个端点**共用这一个函数** —— 形状不一致在结构上就不可能发生。
func (s *Server) masteryState(c fiber.Ctx, pts int, nodes []int, extra int64) fiber.Map {
	return fiber.Map{
		"points":      pts,
		"nodes":       nodes,
		"layer_limit": domain.PerLayerPickLimit,
		"base_slots":  domain.BaseSkillSlots,
		"total_slots": domain.BaseSkillSlots + int(extra),
		"families":    domain.AllMasteryFamilies(),
	}
}

func (s *Server) allocateMastery(c fiber.Ctx) error {
	var body struct {
		NodeID int `json:"node_id"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if err := s.Svc.AllocateMastery(c.RequestCtx(), userIDFrom(c), body.NodeID); err != nil {
		return err
	}
	return s.getMastery(c)
}

// resetMastery 重铸专精：消耗 1 件 mastery_reset 道具清空已点亮节点。
//
// 回执回显**清掉后的真实状态**（复用 getMastery 的字段形状）+ 本次清掉节点数，
// 让客户端拿到的不是「操作成功」四个字，而是可直接刷 UI 的完整状态。
func (s *Server) resetMastery(c fiber.Ctx) error {
	cleared, err := s.Svc.ResetMastery(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	pts, nodes, err := s.Svc.LoadMastery(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	extra, err := s.Svc.ExtraSlots(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	// 形状与 GET /mastery **完全一致**（共用 masteryState），只是多一个
	// reset_cleared 说明「这次清掉了几个节点」。
	state := s.masteryState(c, pts, nodes, extra)
	state["reset_cleared"] = cleared
	return c.JSON(state)
}

// getEquipment 返回装备目录 + 玩家的拥有/装配状态。
func (s *Server) getEquipment(c fiber.Ctx) error {
	items, err := s.Svc.ListEquipment(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

// saveEquipment 整组替换玩家的装配集合。
func (s *Server) saveEquipment(c fiber.Ctx) error {
	var body struct {
		// EquipmentIDs 是玩家**想要装备**的完整集合（不是增量）。
		EquipmentIDs []int `json:"equipment_ids"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	items, err := s.Svc.SetEquippedEquipment(c.RequestCtx(), userIDFrom(c), body.EquipmentIDs)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

func (s *Server) tasks(c fiber.Ctx) error {
	//
	// ⚠️ 第 106 轮：原来这里不校验 scope，
	// 于是 `LoadTasks` 的 `WHERE t.scope = $3` 匹配不到任何行 →
	// **200 + 空列表**，而响应里 `"scope"` 仍**回显那个未知的值**。
	//
	// 实测：`?scope=daliy`（拼错）与 `?scope=Daily`（大小写）→ 都是
	// 200 + 0 条 + 回显原值。
	//
	// 为什么这比「返回了错数据」更糟：玩家看到的是
	// 「**今天没有任务**」—— 一个**看起来完全合理**的答案。
	// 而且它按玩家、按天出现，很可能永远不会被发现。
	// （leaderboard 的 type 是同一个毛病，第 104 轮已修。）
	//
	// 顺序与 `leaderboard` 一致：**先 Has，再取不带默认值的 raw，最后校验**。
	// 理由见那里的注释 —— `c.Query(key, default)` 会把空值吞成默认值。
	scope := "daily"
	if c.RequestCtx().QueryArgs().Has("scope") {
		scope = c.Query("scope")
	}
	if !service.ValidTaskScope(scope) {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			"scope 只能是 daily / weekly / achievement / season")
	}
	items, err := s.Svc.LoadTasks(c.RequestCtx(), userIDFrom(c), scope)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"scope": scope, "items": items}))
}

func (s *Server) claimTask(c fiber.Ctx) error {
	id, err := strconv.Atoi(c.Params("id"))
	if err != nil || id < 1 || id > math.MaxInt32 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "task id 非法")
	}
	reward, err := s.Svc.ClaimTask(c.RequestCtx(), userIDFrom(c), id)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"reward": reward}))
}

func (s *Server) signIn(c fiber.Ctx) error {
	res, err := s.Svc.SignIn(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(res)
}

// signinCalendar 下发服务端权威的七日签到奖励表（第 135 轮）。
func (s *Server) signinCalendar(c fiber.Ctx) error {
	days, err := s.Svc.SignInCalendar(c.RequestCtx())
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"days": days})
}

// signInStatus 回读玩家签到状态（第 141 轮）：已签天数与今日是否可签。
func (s *Server) signInStatus(c fiber.Ctx) error {
	st, err := s.Svc.SignInStatus(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(st)
}

func (s *Server) shop(c fiber.Ctx) error {
	items, err := s.Svc.LoadShop(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"items": items}))
}

func (s *Server) buy(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "item id 非法")
	}
	key, err := idemKey(c)
	if err != nil {
		return err
	}
	if key == "" {
		// 无可选幂等键：现状行为（R134-B 契约：缺省不做去重，老客户端零影响）。
		granted, err := s.Svc.Buy(c.RequestCtx(), userIDFrom(c), id)
		if err != nil {
			return err
		}
		return c.JSON(fiber.Map{"granted": granted})
	}
	// 幂等键的指纹要把 path 里的商品 id 也算进去：商品 id 不在 body 里，
	// 只 hash body 会让「同 key 换商品」被当成同一请求而重放旧响应。
	fingerprint := append([]byte(c.Params("id")+"|"), c.Body()...)
	bodyBytes, replayed, err := s.Svc.BuyIdem(c.RequestCtx(), userIDFrom(c), id,
		key, service.HashRequestBody(fingerprint))
	if err != nil {
		return err
	}
	return sendIdempotent(c, bodyBytes, replayed)
}

func (s *Server) redeem(c fiber.Ctx) error {
	var body struct {
		Code string `json:"code"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	// F3（t167）：入口规范化（去首尾空白、拒绝空码/超长码），
	// 库里的兑换码是精确匹配，空白会让有效码变成无效。
	code, err := normalizeRedeemCode(body.Code)
	if err != nil {
		return err
	}
	reward, err := s.Svc.Redeem(c.RequestCtx(), userIDFrom(c), code)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"reward": reward}))
}

func (s *Server) diagnose(c fiber.Ctx) error {
	levelID, err := queryInt(c, "level_id", 1)
	if err != nil {
		return err
	}
	failed, err := queryInt(c, "failed_times", 1)
	if err != nil {
		return err
	}
	res, err := s.Svc.Diagnose(c.RequestCtx(), int64(userIDFrom(c)), levelID, failed)
	if err != nil {
		return err
	}
	return c.JSON(res)
}
