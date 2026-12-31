// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"math/rand/v2"
	"os"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/laiyipao/server/internal/domain"
)

// ErrSlotBudgetExceeded 装备的技能槽位数超过预算。
//
// 预算是「基础 5 槽 + 专精额外插槽」。此前**完全没有这个校验** ——
// 客户端可以把任意多个技能写进 user_skill_slots，服务端照单全收。
// 引擎会忽略 slot >= activeSlots 的技能，所以这不是刷分漏洞，
// 但它意味着「玩家有几个槽位」完全由客户端说了算，
// 而槽位正是专精树花点数换来的东西。
var ErrSlotBudgetExceeded = errors.New("装备槽位数超过预算")

// --- 战斗 ---

// BattleTokenResp 是开局凭证下发内容。
type BattleTokenResp struct {
	TokenID int64 `json:"token_id"`
	// Seed 必须是字符串：int64 超过 2^53 后 JSON number 在 JS 侧解析即失精，
	// 客户端拿到的种子与库里那个不是同一个数 → 回放哈希必然对不上（I-6 失效）。
	Seed      string    `json:"seed"`
	ExpiresAt time.Time `json:"expires_at"`
	Level     LevelResp `json:"level"`
	Revived   bool      `json:"revived"`
	// ExtraBaseHP 是复活的**额外当前血量**（绝对值，未复活为 0）。
	//
	// ⚠️ 它是客户端**唯一能撑住血量的非关卡来源**，所以必须进
	// `replayHash()` 的 prefix（`miniapp/src/game/engine.ts` 的 `|X` 段）——
	// 否则改本地这一行就能白扛无数次漏怪，而服务端不重算 hash（只存）。
	// 这与 `base_hp` 不在 prefix 里并不矛盾：`base_hp` 由 `level.id`
	// 唯一确定，而这个字段不在关卡里。
	ExtraBaseHP int64          `json:"extra_base_hp"`
	Build       map[string]any `json:"build"`
}

// LevelResp 是关卡下发结构。与 domain.GeneratedLevel 字段一致，
// 但把 64 位种子转成字符串以规避 JS 精度损失。
type LevelResp struct {
	domain.GeneratedLevel
	// SeedStr 是字符串形态的关卡种子
	SeedStr string `json:"seed_str"`
}

// NewLevelResp 把生成器输出转成可安全下发的结构。
func NewLevelResp(gl domain.GeneratedLevel) LevelResp {
	// seed 的权威来源是 levels 表（load() 已在表值为 0 时回退生成器）。
	// 曾用 levelSeedOf(gl) 按 ID 重推，会丢弃表覆盖值，造成 /config.levels[].seed、
	// /levels/:id.seed 与 battle token、replay 的 seed_str 三处不一致。
	// 这里优先用表权威值，仅当为 0 时防御性回退到生成器推导。
	seed := gl.Seed
	if seed == 0 {
		seed = levelSeedOf(gl)
	}
	gl.Seed = 0 // 数字形态不再下发，避免被误用
	return LevelResp{GeneratedLevel: gl, SeedStr: strconv.FormatInt(seed, 10)}
}

// levelSeedOf 从关卡 ID 重新推导出种子（与 domain.GenerateLevel 内部一致）。
func levelSeedOf(gl domain.GeneratedLevel) int64 {
	// GeneratedLevel.Seed 已被清零，这里用可复现的推导：
	// domain 内部 seed = uint64(0x5CA1AB1E) ^ (uint64(id) * phi) 折回 int64
	const phi uint64 = 0x9E3779B97F4A7C15
	return int64(uint64(0x5CA1AB1E) ^ (uint64(gl.ID) * phi))
}

// StartBattle 为一局战斗申请一次性凭证。
//
// 扣体力、生成种子、插入 token 三步在同一事务内 —— 任何一步失败都整体回滚，
// 避免出现"扣了体力没发凭证"或"发了凭证没扣体力"的不一致状态。
func (s *Service) StartBattle(ctx context.Context, userID int64, levelID int) (BattleTokenResp, error) {
	if levelID < 1 || levelID > domain.TotalLevels {
		return BattleTokenResp{}, fmt.Errorf("%w: 关卡 %d 不存在", ErrBadInput, levelID)
	}
	// R660：开战侧改用 levels 表权威关卡，与结算侧同源。
	//
	// 用 PlayerLevelPlayable 而不是 PlayerLevel：开战是「进入」入口，
	// 运营停用的关卡必须被拒（后台确认框的原话是「所有玩家都将无法进入这一关」）。
	// 结算/放弃仍用 PlayerLevel —— 在途的局不因中途停用而卡死。
	// 读库故障时两者都降级到生成器（不 500），仅 ErrNotFound 返回错误。
	gl, glErr := s.PlayerLevelPlayable(ctx, levelID)
	if glErr != nil {
		return BattleTokenResp{}, fmt.Errorf("load level %d: %w", levelID, glErr)
	}

	// 关卡必须已解锁
	var maxStage int
	if err := s.pool.QueryRow(ctx,
		`SELECT max_stage FROM user_progress WHERE user_id = $1`, userID).Scan(&maxStage); err != nil {
		if !errors.Is(err, pgx.ErrNoRows) {
			return BattleTokenResp{}, fmt.Errorf("load progress: %w", err)
		}
	}
	if levelID > maxStage+1 {
		return BattleTokenResp{}, fmt.Errorf("%w: 第 %d 关未解锁（当前最高 %d）", ErrForbidden, levelID, maxStage)
	}

	// 种子取自服务端 PRNG，客户端不得自选 —— 否则客户端可以刷出想要的随机序列
	seed := newBattleSeed()

	// 走 nowFunc：与任务/签到等「今天几号」路径共用同一个可注入时钟。
	expires := nowFunc().Add(s.Cfg().BattleTokenTTL)
	// ⚠️ R133（时间字段写后必读）：`expires_at` 必须从 INSERT 读回。
	// 入参是 Go 的 time.Time（纳秒），PostgreSQL 的 timestamptz 只到微秒 ——
	// 直接回显 `expires`，响应与库里/校验时用的值在亚微秒上不相等。
	var tokenID int64
	usedRevive := false
	err := s.DB.Tx(ctx, func(tx pgx.Tx) error {
		// F1（t167）：并发开局会双扣体力、发两枚凭证。
		//
		// 先锁住钱包行，把同一玩家的开局串行化：后到的事务在拿到锁之后，
		// 它下面的 SELECT 才能看到先到者已提交的凭证（READ COMMITTED
		// 每条语句取新快照），于是被判为「已有进行中的战斗」。
		//
		// 为什么不用部分唯一索引：`WHERE used_at IS NULL` 无法把过期时间
		// 写进谓词（now() 不是 immutable），过期未使用的旧凭证会永久占位；
		// 行锁 + 应用层检查能同时判断 expires_at，且不需要新迁移。
		if _, err := tx.Exec(ctx,
			`SELECT 1 FROM user_wallets WHERE user_id = $1 FOR UPDATE`, userID); err != nil {
			return fmt.Errorf("lock wallet: %w", err)
		}
		var activeID int64
		switch err := tx.QueryRow(ctx,
			`SELECT id FROM battle_tokens
			  WHERE user_id = $1 AND used_at IS NULL AND expires_at > now()
			  ORDER BY id DESC LIMIT 1`, userID).Scan(&activeID); {
		case err == nil:
			return fmt.Errorf("%w: 已有一场进行中的战斗（凭证 %d），请先结算或放弃", ErrBadInput, activeID)
		case !errors.Is(err, pgx.ErrNoRows):
			return fmt.Errorf("check active battle token: %w", err)
		}

		var storedExpiresAt time.Time
		if err := tx.QueryRow(ctx,
			`INSERT INTO battle_tokens (user_id, level_id, seed, expires_at) VALUES ($1,$2,$3,$4)
			 RETURNING id, expires_at`, userID, levelID, seed, expires).Scan(&tokenID, &storedExpiresAt); err != nil {
			return fmt.Errorf("insert battle token: %w", err)
		}
		expires = storedExpiresAt
		if err := s.grantWallet(ctx, tx, userID,
			map[string]int64{"energy": -int64(gl.EnergyCost)}, "battle_start", tokenID); err != nil {
			return err
		}
		// 复活币：与体力**同一事务、同一时机**（开战即扣）。
		//
		// 为什么在开战扣而不是结算扣：结算时才知道有没有真的用到，
		// 而「有没有用到」只有客户端知道 —— 那就成了伪造入口。
		// 开战扣的代价是「进战斗页又退出也扣」，但这与体力的既有模型一致，
		// 玩家本来就接受「开战消耗资源」。
		//
		// 没有币时**静默跳过**而不是报错：复活是可选增益，不是入场券。
		var bal int64
		balErr := tx.QueryRow(ctx,
			`SELECT balance FROM user_tokens WHERE user_id = $1 AND token = 'revive_token'`,
			userID).Scan(&bal)
		switch {
		case balErr != nil && !errors.Is(balErr, pgx.ErrNoRows):
			return fmt.Errorf("read revive balance: %w", balErr)
		case bal >= 1:
			if err := spendToken(ctx, tx, userID, "revive_token", "battle_start", tokenID); err != nil {
				return err
			}
			usedRevive = true
		}
		//  revival 状态必须在**同一事务**内落库，供结算时判定 hp_left 上界。
		//  放在扣币之后：usedRevive 只有读到余额才知道，INSERT 发生得更早。
		if usedRevive {
			if _, err := tx.Exec(ctx,
				`UPDATE battle_tokens SET revived = TRUE WHERE id = $1 AND user_id = $2`, tokenID, userID); err != nil {
				return fmt.Errorf("mark battle token revived: %w", err)
			}
		}
		return nil
	})
	if err != nil {
		return BattleTokenResp{}, err
	}

	// 关卡本体是**原样下发**的。
	//
	// 第 152 轮之前这里会改 `base_hp`（× `domain.ReviveBaseHPMultPermille`），
	// 实测证明**任何倍率都不生效**：漏怪伤害以 `baseHpMax` 为分母
	// （`engine.ts` 的 `baseHpMax / LeakDamageDivisor`），血量与漏怪伤害
	// 同步放大，比值不变，见 domain/revive.go 文件头与
	// README 已知边界第 16 条（实测 100 关 0 关翻盘）。
	//
	// 现在改为下发**额外当前血量**：它加在 `baseHp` 上而**不动 `baseHpMax`**，
	// 这才是「多扛 N 次漏怪」。
	level := gl
	extraBaseHP := int64(0)
	if usedRevive {
		extraBaseHP = domain.ReviveExtraBaseHP(gl)
	}

	build, err := s.LoadBuildSnapshot(ctx, userID)
	if err != nil {
		return BattleTokenResp{}, err
	}
	return BattleTokenResp{
		TokenID:   tokenID,
		Seed:      strconv.FormatInt(seed, 10),
		ExpiresAt: expires,
		Level:     NewLevelResp(level),
		Build:     build,
		// 显式告诉客户端「这一战用了复活币」——
		// 否则玩家只会看到血量莫名变多，不知道道具被消耗在哪。
		//
		// ⚠️ `Revived` 这个字段此前就存在但**从未被赋值**，
		// 于是它恒为 false、客户端也从不读 —— 一个「存在但零消费」的空字段。
		// 复活币落地时它终于有了用途，这里是它第一次被写。
		Revived: usedRevive,
		// 复活的额外血量（绝对值，未复活时为 0）。
		//
		// 单列一个字段而不是塞进 `level.base_hp`：漏怪伤害以 `baseHpMax`
		// 为分母，改 `base_hp` 会同步抬高漏怪伤害，把加成整个抵掉
		// （第 148–152 轮踩过的坑，见 domain/revive.go）。
		ExtraBaseHP: extraBaseHP,
	}, nil
}

// LoadMaxStage 已删除（第 7 轮）：唯一调用方 /me 改走 LoadMeProfile ——
// max_stage 与构筑点数同在 loadBuildParts 的一条 user_progress 查询里，
// 独立方法只会让 /me 多付一次相同列的往返。第 142 轮「服务端权威进度」
// 语义由 LoadMeProfile 的 parts.maxStage 承接。

// newBattleSeed 生成一局战斗的随机种子（第 8 轮起不再查库）。
//
// 此前每局开战都发一条 `SELECT random()` 纯往返 —— 开战是最热路径之一，
// 这条往返什么数据都不取，纯粹是把随机数生成外包给了 PG。
// math/rand/v2 的顶层函数由运行时随机种子（ChaCha8）驱动，不可预测性
// 与 PG random() 相当；种子仍是服务端权威（客户端拿到的就是这一份）。
func newBattleSeed() int64 {
	// 压到正数域（与旧 abs(FLOOR(random() * 2^63-1)) 同一值域）
	return rand.Int64() & math.MaxInt64
}

// SettleResp 是结算返回。
type SettleResp struct {
	BattleID    int64              `json:"battle_id"`
	Result      string             `json:"result"`
	Win         bool               `json:"win"`
	Score       int64              `json:"score"`
	Stars       int                `json:"stars"`
	Clamped     bool               `json:"clamped"`
	ClampNote   string             `json:"clamp_note,omitempty"`
	Loot        map[string]int64   `json:"loot"`
	Wallet      Wallet             `json:"wallet"`
	Power       int64              `json:"power"`
	Rating      domain.BuildRating `json:"build_rating"`
	NewMaxStage int                `json:"new_max_stage"`
}

// SettleBattle 结算一局战斗。
//
// 幂等性由 battle_token.used_at 保证：token 校验失败即拒绝，
// 同一个 token 无法结算两次。事务内同时写战报、盖 token、发掉落、推进进度。
func (s *Service) SettleBattle(ctx context.Context, userID, tokenID int64, in domain.SettleInput) (SettleResp, error) {
	// R80：分段计时。只在**成功**结算的末尾聚合/判定慢日志 —
	// 被拒的结算不走钱的路，混进聚合会把「正常写路径的预算」弄脏。
	tmStart := settleNow()
	var tm SettleTimings

	segStart := settleNow()
	var tok domain.BattleToken
	err := s.pool.QueryRow(ctx,
		`SELECT id, user_id, level_id, seed, issued_at, expires_at, used_at, revived
		 FROM battle_tokens WHERE id = $1 AND user_id = $2`, tokenID, userID).
		Scan(&tok.ID, &tok.UserID, &tok.LevelID, &tok.Seed, &tok.IssuedAt, &tok.ExpiresAt, &tok.UsedAt, &tok.Revived)
	if errors.Is(err, pgx.ErrNoRows) {
		return SettleResp{}, fmt.Errorf("%w: battle token", ErrNotFound)
	}
	if err != nil {
		return SettleResp{}, fmt.Errorf("load battle token: %w", err)
	}
	tm.TokenLoad = settleSince(segStart)

	// R660：结算侧改用 levels 表权威关卡，与开战侧同源。
	// ValidateSettle 的 hp_left 上界与 recomputeEngine 的整局重算都用这份 gl，
	// 两处必须同时切表权威，否则运营改表后合法上报会被误判作弊。
	gl, err := s.PlayerLevel(ctx, tok.LevelID)
	if err != nil {
		return SettleResp{}, fmt.Errorf("load level %d: %w", tok.LevelID, err)
	}
	limits := domain.SettleLimits{
		MinDurationMs: int64(s.Cfg().MinBattleDuration / time.Millisecond),
	}
	// t308：同一个 now 贯穿整次结算。有效期判断（首次校验与核验后的钳制
	// 重校验）必须用同一时刻：两次 time.Now() 之间若跨过 expires_at，
	// 会出现「先通过、后拒绝」或「先拒绝、后通过」的不一致结论。
	// 走 nowFunc（可注入时钟），与任务/签到等路径共用同一时刻来源。
	now := nowFunc()
	res, err := domain.ValidateSettle(tok, gl, in, limits, now)
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle rejected: %w", err)
	}

	// ── replay_skills 语义比对（第 56 轮）──
	//
	// `replay_hash` 整体算不出来（它含战斗中选卡产生的 buff），
	// 但它前缀里的 **S 段**（技能槽配置）不含 buff，可以重算比对。
	//
	// 抓的是：伪造底伤（等价于假报技能等级）、上报另一套技能、槽位错位。
	//
	// ⚠️ 空串**放行**：老客户端不上报这个字段，直接拒会把它们全部锁死。
	// 「没上报」与「上报了但不对」要分开 —— 后者才是作弊。
	//
	// ── 2026-10-14 轮：这条校验改由 RecomputeGate 统一裁决 ──
	//
	// 它是**目前唯一一条已经在跑的「服务端重算」**（整局引擎尚未移植），
	// 所以把它放到闸门下面有两个作用：
	//
	//  1. 闸门从第一天起就有**真实流量**与**真实台账**，
	//     而不是一段要等引擎上线才第一次被执行的新代码 ——
	//     「上线才第一次跑」的观测代码几乎必然带着 bug。
	//  2. 整局引擎接进来时沿用同一条路径、同一个台账、
	//     同一套熔断，不必再设计一次「怎么灰度」。
	//
	// 代价要说清楚：**off 档下这条校验不再拒绝任何人**。
	// 那是刻意的（关掉即恢复旧行为），但必须可发现 ——
	// 所以模式会进启动日志。
	segStart = settleNow()
	if in.ReplaySkills != "" {
		expect, err := s.replaySkillsSegment(ctx, userID)
		if err != nil {
			return SettleResp{}, fmt.Errorf("recompute replay skills: %w", err)
		}
		if in.ReplaySkills != expect {
			// ⚠️ 用 %q 而不是 %s：这两个串可能含大量数字，直接打出来会
			// 让人在日志里一眼扫过去 —— 而这正是排查这类问题最需要看清的东西。
			mismatch := fmt.Errorf(
				"%w：replay_skills 与构筑不符\n上报 %q\n重算 %q",
				ErrReplaySkillsMismatch, in.ReplaySkills, expect)
			// 台账先行：它是这条路径**唯一**的长期证据。
			//
			// ⚠️ battle_id 记 0 —— 这条拒绝发生在写战报**之前**，
			// 所以还没有战报 id。0 是「无战报」的哨兵，不是某条战报。
			// 之所以此刻就要记：这是「上报被拒」唯一留痕的地方，
			// 而此前运营**完全看不到**有谁在被这条校验挡住 ——
			// 一个被反复误伤的老客户端会表现为「玩家说领不到奖励，
			// 服务端日志里只有一条 422，没有任何可查的记录」。
			mode, enforce := s.recomputeVerdict(ctx, ScopeSkills)
			s.RecordRecompute(ctx, RecomputeRecord{
				BattleID:           0,
				UserID:             userID,
				LevelID:            tok.LevelID,
				ReportedScore:      in.Score,
				ReportedKills:      in.Kills,
				ReportedDurationMs: in.DurationMs,
				ReportedHash:       in.ReplayHash,
				MismatchedFields:   []string{"replay_skills"},
				Mode:               mode,
				Rejected:           enforce,
				EngineVersion:      RecomputeEngineVersionSkillsOnly,
			})
			if enforce {
				return SettleResp{}, mismatch
			}
			// 非 enforce 档（off / shadow / 熔断后）：只记录，继续正常发奖。
			// 必须同时留一行服务端日志 —— 否则「台账里有不符但结算成功」
			// 这件事只有主动查台账的人看得见。
			fmt.Fprintf(os.Stderr,
				"[recompute] req=%s replay_skills 不符但未拒发（mode=%s, user=%d, level=%d）\n",
				TraceIDFrom(ctx), mode, userID, tok.LevelID)
		}
	}
	tm.SkillsCheck = settleSince(segStart)

	// ⚠️ 三个上报集合**必须归一化 nil**，否则会写成 JSON `null`。
	//
	// `json.Marshal(map[string]int(nil))` 返回 `[]byte("null")`，
	// 存进 jsonb 列就是 jsonb `null`（注意不是 SQL NULL）。
	//
	// 后果有两条，都是实测过的：
	//
	//  1. **统计静默漏行**。看板的反应分布查询写的是
	//     `WHERE reactions_used <> '{}'::jsonb`，而
	//     `null <> '{}'` 在 SQL 里求值为 NULL（不是 true），
	//     所以这些行被排除。实测 58 行里有 8 行（13.8%）带 jsonb null。
	//
	//     ⚠️ **不要**拿「少统计了多少反应次数」来量化这个 bug。
	//     `reactions`（标量）与 `sum(reactions_used)`（map 之和）在引擎里
	//     是相邻两行自增（engine.ts 的 reactionsCount++ / reactionsUsed[k]++），
	//     本应恒等；但现有 58 行**全是 e2e 手搓的 payload**，两者互相矛盾
	//     （例：标量 90 / map 之和 53，全表 0 行相等）。
	//     拿它们相减得到的「漏了多少」是拿矛盾数据算出来的，没有意义。
	//     —— 这是我在本轮犯的第 13 次「前提不成立」。
	//  2. **任何 JSONB 函数调用会直接报错**。
	//     `jsonb_each_text(jsonb 'null')` 抛
	//     「不能在非对象上调用 jsonb_each_text」——
	//     将来谁写一条更合理的聚合 SQL，会当场崩掉。
	//
	// 触发条件不需要恶意：客户端省字段、第三方工具、老版本客户端
	// 都会走到这里。e2e 的「谎报星级」用例就是故意省掉这三个字段的。
	//
	// 2026-10-21（P2-9）：这四处曾经是 `_ =`（忽略错误）。
	//
	// `_ =` 在这里的后果不是「少一个字段」，而是**写进库里的是空值**：
	// 序列化失败 → raw 为 nil → jsonb 列写成 null/空。
	// 运营看到的是「这一局没用任何元素 / 没触发任何反应 / 没有地形」，
	// 而真相是「数据坏了」。
	//
	// 与第 149 轮（admin 侧的 fail-loud）同口径：**出错必须响**。
	elementsRaw, err := marshalJSON(orEmptyMap(in.ElementsUsed))
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle: elements_used 序列化失败: %w", err)
	}
	reactionsRaw, err := marshalJSON(orEmptyMap(in.ReactionsUsed))
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle: reactions_used 序列化失败: %w", err)
	}
	terrainRaw, err := marshalJSON(orEmptySlice(in.TerrainUsed))
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle: terrain_used 序列化失败: %w", err)
	}
	// R15 逐次反应时间线：服务端归一化（上限截断/合法 key/字段校验）后落库，
	// 仅作战报展示；不参与结算裁决、score/loot/replay_hash。
	timeline, err := domain.NormalizeReactionTimeline(in.ReactionTimeline.Events)
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle: reaction_timeline 非法: %w", err)
	}
	timelineRaw, err := marshalJSON(timeline)
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle: reaction_timeline 序列化失败: %w", err)
	}

	// 选牌决策序列：I-6 重放闭环的最后一环。
	// 逗号分隔的紧凑文本，-1 表示该波跳过。
	picks := make([]string, 0, len(in.CardPicks))
	for _, p := range in.CardPicks {
		picks = append(picks, strconv.Itoa(p))
	}
	cardPicks := strings.Join(picks, ",")

	segStart = settleNow()
	// ⚠️ build_snapshot 存的是**当时的玩家构筑**，不是 settle 上报原文。
	// 回放哈希由「关卡 + 种子 + 构筑」三者共同决定（见 I-6），
	// 若这里只存上报数据，客户端重放时拿不到技能与养成属性，
	// 算出的哈希必然对不上 —— 验真会把所有正常对局都判成伪造。
	buildSnapshot, err := s.LoadBuildSnapshot(ctx, userID)
	if err != nil {
		return SettleResp{}, fmt.Errorf("load build snapshot: %w", err)
	}
	tm.BuildLoadPre = settleSince(segStart)
	// 上报原文另存一档，供审计与纠纷追溯
	buildSnapshot["settle_input"] = in
	//
	// ⚠️ build_snapshot 是**回放哈希与验真的锚点**（I-6）。
	// 序列化失败时若继续，库里会存下一份**空的**构筑快照 ——
	// 之后每一次重放都拿不到技能与养成属性，算出的哈希必然对不上，
	// 于是**所有正常对局都被判成伪造**。
	// 所以这里必须让结算失败（fail-loud），而不是写个空壳进去。
	buildRaw, err := marshalJSON(buildSnapshot)
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle: build_snapshot 序列化失败（回放哈希的锚点，不能写空）: %w", err)
	}

	// ── 整局引擎重算（R1，第 87 轮）──
	//
	// 位置在**事务之前**，与上面那段 S 段校验同一个理由：
	// 拒绝发生时还没有战报 id，台账里记 battle_id = 0。
	// 放进事务里会让「拒绝」也要开一个事务去写台账，
	// 而台账写入本来就该独立于被拒的那次结算。
	//
	// 传 buildRaw（JSON 原文）而不是 buildSnapshot（map）——
	// 那条路径保证了两端的字段名/类型/缺省值逐字一致，
	// 而 map → struct 的手工转换会在每个字段上多一个出错点。
	segStart = settleNow()
	verified, err := s.recomputeEngine(ctx, userID, tok, gl, buildRaw, in)
	if err != nil {
		return SettleResp{}, err
	}
	tm.Recompute = settleSince(segStart)

	// t269/F1：score 余量只容忍噪声，不得换来更高星档。
	// 核验分低于上报分时按核验分重算星级与掉落（ValidateSettle 是纯函数，不额外读库）。
	// 必须在 loot 序列化之前做：掉落随星级变化，先序列化就会把旧档写进战报。
	//
	// t308：shadow/off 档在「算出来但不一致」时 verified 为 nil → 不钳制。
	// 这是有意的：这两档只观测/记账，不改玩家可见的结果；钳制只在哈希与引擎
	// 一致（verified 非 nil）时生效，此时它是纠错（余量不得提星）而不是处罚。
	// enforce 档的不符由 recomputeEngine 里的 recordWholeBattleMismatch 拒发。
	if verified != nil {
		res, err = clampSettleToVerifiedScore(tok, gl, in, limits, res, *verified, now)
		if err != nil {
			return SettleResp{}, fmt.Errorf("settle rejected after score verification: %w", err)
		}
	}
	lootRaw, err := marshalJSON(res.Loot)
	if err != nil {
		return SettleResp{}, fmt.Errorf("settle: loot 序列化失败: %w", err)
	}

	// 第 143 轮：本局通关时的战力，写进 level_stars.min_power_clear（效率榜 L-2）。
	// 修前 upsert 恒写 0 且 ON CONFLICT 不更新 → 效率榜 `WHERE min_power_clear > 0`
	// 恒零行，整个榜单自出生起就是死代码。只在胜利时记 —— 失败局保持 0，
	// 由下方 ON CONFLICT 的 CASE 保证不覆盖历史最好值。
	var minPower int64
	if res.Win {
		minPower = s.ComputePowerFor(buildSnapshot)
	}

	resp := SettleResp{}
	var newMax, newMasteryPoints int
	var leveledUp bool
	// R137：commit 段只管计时。起点打在事务回调返回前，
	// 终点在 DB.Tx 返回后 → 覆盖 COMMIT 墙钟（synchronous_commit 的成本全在这里）。
	// 回调提前报错时 commitSeg 保持零值，下面不记这一段（不伪造耗时）。
	var commitSeg time.Time
	err = s.DB.Tx(ctx, func(tx pgx.Tx) error {
		// 1) 抢占 token：条件更新保证并发下只有一个请求能成功
		//
		// ⚠️ 带 `AND user_id = $2` 不改变幂等语义，但把归属钉进语句自己：
		// 上面 `FROM battle_tokens WHERE id = $1 AND user_id = $2` 已经
		// 取过归属并校验过 level/过期，所以此处**不是**可利用的越权。
		// 写成只有 `id` 的形式则是「调用点保证、语句不保证」—— 与本轮
		// 修的 gems.go / defenses 三处同型。归属守卫（
		// ownership_scan_test.go）覆盖 UPDATE 之后会盯着这里。
		txSeg := settleNow()
		tag, err := tx.Exec(ctx,
			`UPDATE battle_tokens SET used_at = now() WHERE id = $1 AND user_id = $2 AND used_at IS NULL`,
			tokenID, userID)
		if err != nil {
			return fmt.Errorf("claim token: %w", err)
		}
		if tag.RowsAffected() == 0 {
			return fmt.Errorf("%w: 该战斗凭证已被结算", ErrForbidden)
		}
		tm.TxClaim = settleSince(txSeg)

		// 2) R81：预取战报 id，把 INSERT 挪到事务**最后**。
		//
		// 实测动机（R81 探针，1M 库 8 并发）：
		// R63/R64 触发器在 INSERT 时 UPDATE dashboard_* 计数热点行，
		// 行锁从 INSERT 守到 COMMIT —— 实测守锁 P50≈16ms（wallet/progress/
		// stars/tasks 四段），热点行串行容量 ≈60/s，8 并发下 85% 的活跃
		// 采样在等这把锁（wait_event=transactionid），tx_insert P95 277ms
		// 里 99% 是排队。把 INSERT 挪到紧邻 COMMIT 的位置后，
		// 守锁时间 = 触发器执行 + COMMIT ≈ 1ms 量级。
		//
		// nextval 只推进序列、不写任何表，本身不拿热点行锁。
		// 事务回滚会留 id 空洞 —— 序列本就不保证无空洞
		// （任何回滚的 INSERT 同样留洞），无连续性依赖。
		//
		// wallet_flows.ref_id 是无 FK 的逻辑引用（00006），
		// 流水先于战报写入在事务内不可见，原子性不变。
		txSeg = settleNow()
		var battleID int64
		if err := tx.QueryRow(ctx,
			`SELECT nextval('battle_records_id_seq')`).Scan(&battleID); err != nil {
			return fmt.Errorf("prefetch battle id: %w", err)
		}
		tm.TxPrefetch = settleSince(txSeg)

		// 3) 推进进度与统计（带回新专精点数与是否跨级，供事务后复用 —— R81）
		txSeg = settleNow()
		var perr error
		newMax, newMasteryPoints, leveledUp, perr = s.applyProgress(ctx, tx, userID, gl.ID, res.Win, int64(in.Kills))
		if perr != nil {
			return perr
		}
		tm.TxProgress = settleSince(txSeg)

		// 4) 更新关卡星级（取历史最好）
		//
		// ⚠️ 只在**胜利**时写（t184 W3/W4，t190）：stars 是「本局分数对应的
		// 星级」（battle.go computeStars），失败局同样可以 >0；而选关页把
		// stars>0 当「已通关」（stage.vue cleared = starOf > 0）。失败局也写
		// 的话，一局高分失败就会把没通的关永久显示成已通关；best_score 同理
		// （当前无读取方，但语义同样只属于胜利）。clears 本就按胜利取值、
		// min_power_clear 失败局为 0，所以整条跳过与逐列门控结果一致，
		// 而且失败局不再留下任何星级行。
		//
		// min_power_clear：第 143 轮起真的写值了 —— 效率榜（L-2）靠它排名。
		// 两侧 >0 取更小（「通关时用的最低战力」）。
		txSeg = settleNow()
		if res.Win {
			if _, err := tx.Exec(ctx, `
			INSERT INTO level_stars (user_id, level_id, stars, best_score, clears, min_power_clear)
			VALUES ($1,$2,$3,$4,$5,$6)
			ON CONFLICT (user_id, level_id) DO UPDATE SET
				stars = GREATEST(level_stars.stars, EXCLUDED.stars),
				best_score = GREATEST(level_stars.best_score, EXCLUDED.best_score),
				clears = level_stars.clears + EXCLUDED.clears,
				min_power_clear = CASE
					WHEN EXCLUDED.min_power_clear > 0 THEN
						CASE WHEN level_stars.min_power_clear > 0
							THEN LEAST(level_stars.min_power_clear, EXCLUDED.min_power_clear)
							ELSE EXCLUDED.min_power_clear END
					ELSE level_stars.min_power_clear END`,
				userID, gl.ID, res.Stars, res.Score, boolToInt(res.Win), minPower); err != nil {
				return fmt.Errorf("upsert level stars: %w", err)
			}
		}
		tm.TxStars = settleSince(txSeg)

		// 5) 任务进度
		//
		// ⚠️ max_stage 只在**胜利**时推进：它是「已解锁关卡」的口径
		// （user_progress.max_stage 同样只在胜利时写，见 applyProgress），
		// 而成就「通关第 100 关」用的就是这个指标（seeder/seed.go）。
		// 失败局也推进的话，在第 100 关首战失败即可完成该成就。
		txSeg = settleNow()
		taskDeltas := map[string]int64{
			"kills":     int64(in.Kills),
			"clears":    int64(boolToInt(res.Win)),
			"reactions": int64(in.Reactions),
		}
		if res.Win {
			taskDeltas["max_stage"] = int64(gl.ID)
		}
		if err := s.bumpTasks(ctx, tx, userID, taskDeltas, nowFunc()); err != nil {
			return err
		}
		tm.TxTasks = settleSince(txSeg)

		// 6) 发掉落（钱包**最后**加锁，见下）
		//
		// 顺序不是随手排的：钱包行是玩家所有写路径共用的热行，
		// 而领奖（ClaimTask）与签到（SignIn）的事务是
		// 「先 user_tasks 行、后 user_wallets 行」。
		// 结算若反过来「先钱包、后任务行」，两条路径并发就是 ABBA：
		// 结算持钱包等任务行，领奖持任务行等钱包 → 40P01 死锁，双 500。
		//
		// 锁序契约由 settle_lock_order_test.go 钉住（真实 SettleBattle +
		// 阻塞事务观测锁持有关系）。改这里的顺序之前先看那条用例。
		txSeg = settleNow()
		if err := s.grantWallet(ctx, tx, userID, res.Loot, "battle_reward", battleID); err != nil {
			return err
		}
		tm.TxWallet = settleSince(txSeg)

		// 7) 写战报 —— 事务**最后**一步（见上方 R81 注释）。
		//
		// 触发器（R63/R64 增量累加）内联在这条 INSERT 里，拆不出去 ——
		// 本段 = 插入 + 触发器；触发器份额见 settle_timing.go 文件头。
		// 显式 id（第 2 步预取）让本段可以挪到 COMMIT 紧邻处。
		txSeg = settleNow()
		if _, err := tx.Exec(ctx, `
			INSERT INTO battle_records (id, user_id, level_id, battle_token_id, result, stars, score,
				kills, leaked, hp_left, wave_reached, duration_ms, shots, hits, reactions, heat_max,
				elements_used, reactions_used, terrain_used, build_snapshot, replay_hash, loot, card_picks,
				reaction_timeline)
			VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24)`,
			battleID, userID, gl.ID, tokenID, resultStr(res.Win), res.Stars, res.Score,
			in.Kills, in.Leaked, in.HPLeft, in.WaveReached, in.DurationMs,
			in.Shots, in.Hits, in.Reactions, in.HeatMax,
			elementsRaw, reactionsRaw, terrainRaw, buildRaw, in.ReplayHash, lootRaw, cardPicks,
			timelineRaw,
		); err != nil {
			return fmt.Errorf("insert battle record: %w", err)
		}
		tm.TxInsert = settleSince(txSeg)

		resp.BattleID = battleID
		resp.Result = resultStr(res.Win)
		resp.Win = res.Win
		resp.Score = res.Score
		resp.Stars = res.Stars
		resp.Clamped = res.Clamped
		resp.ClampNote = res.ClampReason
		resp.Loot = res.Loot
		resp.NewMaxStage = newMax
		commitSeg = settleNow()
		return nil
	})
	if err != nil {
		return SettleResp{}, err
	}
	if !commitSeg.IsZero() {
		tm.TxCommit = settleSince(commitSeg)
	}

	// 第 5 轮：收尾三连里 LoadWallet 与构筑快照互不依赖，**并行**执行；
	// computeRating 依赖 build，等两者就绪后再跑（与 /me 的两阶段同款）。
	// 错误语义保持原顺序：先钱包后构筑，任一失败 fail-loud。
	// 第 6 轮：评分的点数从快照的 parts 带入，不再二次查 user_progress。
	//
	// R81：构筑**不再重读第二遍** —— 复用事务前的 buildSnapshot。
	//
	// 一致性论证：结算事务内会改构筑相关数据的只有 applyProgress：
	//   - mastery_points 每次重算 → 新值由 RETURNING 带回，直接喂 computeRating；
	//   - 技能/装备/专精节点的**既有行**不动；唯一变化是跨级时**新增**
	//     解锁行（user_skills / 装备）。因此：
	//       非跨级：构筑快照逐位等于事务后重读的结果，直接复用；
	//       跨级：   skills/equipment 集合变了，走老路径重读（罕见，一局一次）。
	// 钱包必须重读（余额在事务里变了），保留 goroutine。
	txSeg := settleNow()
	var (
		tailWg sync.WaitGroup
		w      Wallet
		werr   error
		build  map[string]any
		parts  buildParts
		berr   error
	)
	tailWg.Add(1)
	go func() {
		defer tailWg.Done()
		w, werr = s.LoadWallet(ctx, userID)
	}()
	if leveledUp {
		tailWg.Add(1)
		go func() {
			defer tailWg.Done()
			build, parts, berr = s.loadBuildSnapshotFull(ctx, userID)
		}()
	} else {
		build = buildSnapshot
		parts = buildParts{masteryPoints: newMasteryPoints}
	}
	tailWg.Wait()
	tm.TailLoad = settleSince(txSeg)
	if werr != nil {
		return SettleResp{}, werr
	}
	if berr != nil {
		return SettleResp{}, berr
	}
	resp.Wallet = w

	// R137：纯内存收尾 —— computeRating/computePower/flushLeaderboards。
	tailSeg := settleNow()
	resp.Rating = computeRating(build, parts.masteryPoints)
	resp.Power = computePower(build)

	// 结算成功后立刻让**榜单**缓存失效（2026-10-23）。
	//
	// # 为什么必须在这里
	//
	// 榜单缓存 15 秒，而 `/me/rank` 刻意**不缓存**（玩家刚打完看到旧名次
	// 最容易被当成 bug）。两者一快一慢，同一屏上就会自相矛盾：
	// 「我的排名 第 5」配着一份 15 秒前的列表 —— 玩家可能不在那 50 条里，
	// 或高亮在旧位置。
	//
	// 结算是最关键的写路径：它改变的正是榜单分数。在这里 flush，
	// 玩家打完 → 打开排行页 → 列表与名次都是新的。
	// 剩下能看到的陈旧只来自「别人打完」，那对本人无感。
	//
	// ⚠️ 只 flush 榜单，**不 flush 看板**：看板 30 秒的缓存正是它存在的理由，
	// 而结算在活跃期几秒一次，flush 它等于把缓存取消掉。
	s.flushLeaderboards()
	tm.TailCompute = settleSince(tailSeg)

	// R80：成功结算入账分段耗时（聚合 + 超阈值慢日志 + 探针采样钩子）。
	tm.Total = settleSince(tmStart)
	s.recordSettleTiming(ctx, tm, resp.BattleID, userID)
	if settleTimingProbe != nil {
		settleTimingProbe(tm)
	}

	return resp, nil
}

func resultStr(win bool) string {
	if win {
		return "win"
	}
	return "lose"
}

func boolToInt(b bool) int {
	if b {
		return 1
	}
	return 0
}

// applyProgress 推进关卡进度与累计统计。
// clampSettleToVerifiedScore 用整局重算核验出的分数上界重算结算结果。
//
// t269/F1：score 的 max(5%,100) 余量只用于容忍分数噪声（跨发版 config 漂移），
// 不能换来更高星档与对应掉落。核验分低于上报分时，按核验分重新校验一次
// （ValidateSettle 是纯函数），星级/掉落/胜利等全部从同一份输入重新导出，
// 避免「星级用上报分、其它字段用校验分」的不一致。
func clampSettleToVerifiedScore(
	tok domain.BattleToken, gl domain.GeneratedLevel, in domain.SettleInput,
	limits domain.SettleLimits, res domain.SettleResult, verified domain.ReplayStats, now time.Time,
) (domain.SettleResult, error) {
	if verified.Score < in.Score {
		in.Score = verified.Score
	}
	// P1：scoreCapFor 的时长基准必须用引擎重算的真值，不能用客户端上报时长。
	// 客户端墙钟只会因卡顿/切后台而偏大；若按上报时长算速率额度，玩家把
	// duration_ms 报大到重放容差上界即可抬高 scoreCapFor，让本来该被裁剪的
	// 分数免于裁剪并提星——哪怕 in.Score == verified.Score（不触发分数不符）
	// 也会虚报 duration_ms 骗过首次 scoreCapFor。因此时长不一致就必须按真值重算，
	// 不能只在 verified.Score < res.Score 时才钳制。
	if verified.DurationMs > 0 {
		// LAI-3-06：verified.DurationMs 是 int64，直接收窄为 int 在 32 位平台或极端值下
		// 会溢出。与 ValidateSettle 同一可信上界（24h）先做边界检查——超过上界的值
		// 本就会被拒，提前拒绝既避免收窄溢出，又给出明确错误。
		if verified.DurationMs > domain.MaxPlausibleDurationMs {
			return res, fmt.Errorf("%w：重算时长 %dms 超过可信上界 %dms（24 小时）",
				domain.ErrInvalidField, verified.DurationMs, domain.MaxPlausibleDurationMs)
		}
		in.DurationMs = int(verified.DurationMs)
	}
	clamped, err := domain.ValidateSettle(tok, gl, in, limits, now)
	if err != nil {
		return res, err
	}
	if clamped.Score == res.Score && clamped.Stars == res.Stars {
		return res, nil
	}
	clampedScore := clamped.Score
	reason := fmt.Sprintf("得分按整局重算值钳制：%d → %d（余量内抬分不得提星）", res.Score, clampedScore)
	if res.Clamped && res.ClampReason != "" {
		reason = res.ClampReason + "；" + reason
	}
	clamped.Clamped = true
	clamped.ClampReason = reason
	return clamped, nil
}

// applyProgress 结算一局后的进度写入。
//
// ⚠️ 第 103 轮移除了 `reactions` 参数 —— 它从未被使用：
//
//	原签名：…(…, win bool, kills, reactions int64)
//	函数体：SQL 只用 $1..$4 = userID / win / levelID / kills
//
// `user_progress` 表里也**没有** `total_reactions` 列（00003 迁移），
// 所以它不是「忘了写进某个已有列」，而是这个计数从来没被设计过。
//
// 由 `TestNoFunctionIgnoresAParameter` 抓到 —— 那种守卫只盯 `ctx`
// 会漏掉它：`reactions` 没有 ctx 那样显眼的副作用，
// 它只是「看起来多余」，于是更容易长期存在。
func (s *Service) applyProgress(ctx context.Context, tx pgx.Tx, userID int64, levelID int, win bool, kills int64) (int, int, bool, error) {
	var newMax int
	var newExp int64
	var newMasteryPoints int
	err := tx.QueryRow(ctx, `
		UPDATE user_progress
		   SET max_stage = GREATEST(max_stage, CASE WHEN $2 THEN $3 ELSE max_stage END),
		       level_exp = level_exp + 50 + $4,
		       total_battles = total_battles + 1,
		       total_kills = total_kills + $4,
		       mastery_points = LEAST(3 + FLOOR((level_exp + 50 + $4) / 1000), 2147483647)::int,
		       updated_at = now()
		 WHERE user_id = $1
		 RETURNING max_stage, level_exp, mastery_points`,
		userID, win, levelID, kills).Scan(&newMax, &newExp, &newMasteryPoints)
	if err != nil {
		return 0, 0, false, fmt.Errorf("update progress: %w", err)
	}

	// 等级解锁（已知边界第 29 条的发放侧）：结算事务内按**更新后的**
	// level_exp 补发基础技能。上面 UPDATE 完成后子查询读到的是新值。
	//
	// 等级口径只有一处定义（`domain.PlayerLevelDivisor`）——
	// 同一个量在两处各写一份常量，漂了不报错（工程约束 4）。
	//
	// 三段论：
	//   1. 只解锁**基础技能** —— `id NOT IN (SELECT output_skill_id FROM skill_recipes)`
	//      把 18 个合成技能排除在外，它们由**熔炼**发放（`synthesis.go`），
	//      其 unlock_level 30..62 是熔炼门槛；
	//   2. `ON CONFLICT DO NOTHING` 幂等 —— 重复结算/重复跨级不会重复发放；
	//   3. 老玩家无需回填脚本：任意一场**跨级**结算即按当前等级补齐。
	//
	// 消费侧契约不动：未解锁技能装备/升级仍一律 400（routes_e2e_test.go 既有断言）。
	//
	// # 第 10 轮：未跨级的结算跳过两条解锁语句
	//
	// 两条解锁 INSERT 之前**每场结算都跑**（各带一次目录表扫描），而绝大多数
	// 结算并不跨级 —— 语句跑了却解不出任何东西。等级由 level_exp 唯一决定
	// （exp/divisor），UPDATE RETURNING 带出新值、旧值 = 新值 −（50 + kills），
	// 纯 Go 判断即可守卫：不跨级 0 条语句，跨级行为与之前逐位一致。
	// 回填语义仍是「任意一场跨级结算补齐」（注释 3 从「任意一场」收紧，
	// 与实际可观察行为一致 —— 未跨级的结算本来也解不出新东西）。
	oldExp := newExp - (50 + kills)
	if oldExp < 0 {
		oldExp = 0
	}
	if newExp/domain.PlayerLevelDivisor > oldExp/domain.PlayerLevelDivisor {
		if _, err := tx.Exec(ctx, `
			INSERT INTO user_skills (user_id, skill_id)
			SELECT $1, s.id
			  FROM skills s
			 WHERE s.unlock_level <= (SELECT FLOOR(p.level_exp / $2) FROM user_progress p WHERE p.user_id = $1)
			   AND s.id NOT IN (SELECT output_skill_id FROM skill_recipes)
			ON CONFLICT (user_id, skill_id) DO NOTHING`,
			userID, domain.PlayerLevelDivisor); err != nil {
			return 0, 0, false, fmt.Errorf("unlock skills by level: %w", err)
		}

		// 装备同理按等级解锁（2026-10-21 P4-1）。
		//
		// 为什么必须有这一条：装备的**战斗效果**一直存在
		// （`base_armor` / `base_bonus_pct` 会被读进攻方），
		// 但 18 件目录里此前只有 2 件（注册时赠送）玩家拿得到，
		// 而且**没有获取途径**。于是「装备系统」在玩法上等于不存在 ——
		// 玩家少了一个成长维度，而界面上还摆着 18 件装备的目录。
		//
		// 幂等（ON CONFLICT DO NOTHING）：老玩家任意一场跨级结算即回填。
		// 新解锁的装备**默认不装备** —— 让玩家自己选，
		// 否则「自动穿上」会悄悄改变他的构筑。
		if err := grantEquipmentByLevel(ctx, tx, userID); err != nil {
			return 0, 0, false, err
		}
		return newMax, newMasteryPoints, true, nil
	}
	return newMax, newMasteryPoints, false, nil
}

// --- 构筑 ---

// BuildSnapshot 是一次构建的完整快照。
type BuildSnapshot struct {
	Skills      map[string]any `json:"skills"`
	Slots       []int          `json:"slots"`
	Equipment   []int          `json:"equipment"`
	Mastery     map[string]any `json:"mastery"`
	MasteryList []int          `json:"mastery_nodes"`
	Elements    []string       `json:"elements"`
	Works       []int          `json:"works"`
	Raw         map[string]any `json:"raw"`
}

// LoadBuildSnapshot 读取玩家当前构筑。
func (s *Service) LoadBuildSnapshot(ctx context.Context, userID int64) (map[string]any, error) {
	m, _, err := s.loadBuildSnapshotFull(ctx, userID)
	return m, err
}

// loadBuildSnapshotFull 在构筑快照之外把 buildParts 原始件一并带回
// （第 6 轮）：紧随其后的 computeRating 直接用 parts.masteryPoints，
// 不再对 user_progress 单独发第二次查询。
// settle / SaveDefense / /me 三条路径都是「快照 → 评分」紧邻调用，全部受益。
func (s *Service) loadBuildSnapshotFull(ctx context.Context, userID int64) (map[string]any, buildParts, error) {
	// 一趟查齐 6 张表（build_parts.go）：旧路径逐个方法自己查库，
	// 专精节点查 3 遍、点数 2 遍、装备 2 遍，合计 12 条串行往返；
	// 本端点挂在 /battle/token 与 /battle/settle 两条最热路径上。
	parts, err := s.loadBuildParts(ctx, userID)
	if err != nil {
		return nil, parts, err
	}
	snap, err := buildSnapshotFromParts(parts)
	if err != nil {
		return nil, parts, err
	}
	return snap, parts, nil
}

// loadBuildSnapshotFullOn 在给定 sender 上读构筑快照，供幂等写事务复用。
//
// pgx.Tx 满足 batchSender（有 SendBatch），因此在写事务内调用它读到的
// 是本事务前面的写已生效的构筑；这正是「升级/熔炼前快照」需要的语义。
// 与 loadBuildSnapshotFull 共用 buildSnapshotFromParts，避免两份装配漂移。
func (s *Service) loadBuildSnapshotFullOn(ctx context.Context, sender batchSender, userID int64) (map[string]any, buildParts, error) {
	parts, err := loadBuildPartsOn(ctx, sender, userID)
	if err != nil {
		return nil, parts, err
	}
	snap, err := buildSnapshotFromParts(parts)
	if err != nil {
		return nil, parts, err
	}
	return snap, parts, nil
}

// buildSnapshotFromParts 把一趟查询拿到的原件装配成构筑快照（纯函数）。
// 普通路径（pool）与幂等路径（tx）共用，确保两条路径下发的 build 同形。
func buildSnapshotFromParts(parts buildParts) (map[string]any, error) {
	slots, elements := parts.skills, parts.elements
	equip := parts.equipment
	masteryNodes := parts.masteryNodes
	// 攻方属性由服务端权威下发。客户端绝不能自己猜 ——
	// 两端各算一套的话，回放哈希必然对不上，I-6 会变成永远失败的机制。
	att := attackerFromParts(parts)
	// ⚠️ build 快照里 `skill_ids` 这个 key 是历史遗留的**误命名**：
	// 它装的其实是 loadSkillsAndSlots 返回的「元素名集合」（fire/ice/...），
	// 不是技能 id。而 /me/loadout 响应里的 `skill_ids` 是真的技能 id 数组 ——
	// 同名不同义，任何按名字推断语义的消费者都会踩坑。
	//
	// 这里同时下发两个 key：elements 是正确名，skill_ids 作为 deprecated
	// 别名保留，因为历史战报的 build_snapshot（存在 battle_records 里）
	// 只有旧名，改名会让那些战报无法重放。读取方一律走 buildElements()。
	// ⚠️ `active_slots` 与 `attacker` 放在一起下发，而不是让客户端另外查
	// `/mastery` —— 两者都是「服务端权威的战斗输入」，
	// 客户端绝不能自己算（I-6 的前提：两端各算一套哈希必然对不上）。
	// 放在同一个响应里也避免了战斗路径上多一次往返。
	extra := extraSlotsFrom(masteryEffectFrom(masteryNodes, parts.masteryPoints))
	// 槽位预算校验：与旧路径相同，在装配完成后做一次（超预算 → 拒绝开战）。
	if err := slotBudgetCheck(parts.occupied, extra); err != nil {
		return nil, err
	}
	activeSlots := int(domain.ActiveSlots + extra)
	if activeSlots > MaxActiveSlots {
		activeSlots = MaxActiveSlots
	}
	return map[string]any{
		"snapshot_keys_version": 2,
		"skills":                slots,
		"elements":              elements,
		"skill_ids":             elements, // deprecated: 实际是元素名
		"equipment":             equip,
		"mastery_nodes":         masteryNodes,
		"attacker":              toView(att),
		"active_slots":          activeSlots,
	}, nil
}

// buildElements 从构筑快照里取元素名集合。
//
// 优先读新名 elements，回退到旧的误命名 skill_ids ——
// 这样历史战报（build_snapshot 是在改动之前写进库的）仍能算出构筑评分。
func buildElements(build map[string]any) []string {
	if v, ok := build["elements"].([]string); ok && len(v) > 0 {
		return v
	}
	if v, ok := build["skill_ids"].([]string); ok {
		return v
	}
	return nil
}

// checkSlotBudget 校验「已装备的槽位数」不超过预算。
//
// 预算 = domain.BaseSkillSlots（4 主动 + 1 被动）+ 专精「额外插槽」。
//
// ⚠️ 判定用**去重后的槽位个数**，不用技能条数：
// 多个不同 skill 写进同一 slot 仍然只占一个槽，
// 而按条数判会把「数据写错」误报成「超预算」。
func (s *Service) checkSlotBudget(ctx context.Context, userID int64, occupied map[int]bool) error {
	extra, err := s.ExtraSlots(ctx, userID)
	if err != nil {
		return err
	}
	budget := int(domain.BaseSkillSlots + extra)
	if n := len(occupied); n > budget {
		return fmt.Errorf(
			"%w：已装备 %d 个槽位，预算 %d 个（基础 %d + 专精额外 %d）",
			ErrSlotBudgetExceeded, n, budget, domain.BaseSkillSlots, extra,
		)
	}
	return nil
}

func (s *Service) loadSkillsAndSlots(ctx context.Context, userID int64) (map[string]any, []string, error) {
	// 查询与装配走 build_parts.go 的共享件（loadSkillsRows/skillsRowsToMaps），
	// 与 LoadBuildSnapshot 的新路径同一份 SQL 与装配逻辑。
	skills, elements, occupied, err := s.loadSkillsRows(ctx, userID)
	if err != nil {
		return nil, nil, err
	}
	// 槽位校验：装备的技能数不得超过「基础槽位 + 专精额外插槽」。
	//
	// ⚠️ 此前**完全没有这个校验** —— 客户端可以把任意多个技能写进
	// `user_skill_slots`，服务端照单全收。
	// 引擎会忽略 `slot >= activeSlots` 的技能，所以这不是刷分漏洞，
	// 但它意味着**「玩家有几个槽位」完全由客户端说了算**，
	// 而槽位正是专精树第 3 层花点数换来的东西。
	//
	// 判据用**去重后的槽位数**而不是技能条数：同一槽位重复写
	// （`user_skill_slots` 有 (user_id, skill_id) 主键，重复的是不同 skill_id
	// 写进同一 slot）不该被算成两个槽。
	if err := s.checkSlotBudget(ctx, userID, occupied); err != nil {
		return nil, nil, err
	}
	return skills, elements, nil
}

func (s *Service) loadEquipment(ctx context.Context, userID int64) ([]int, error) {
	// 共享件（build_parts.go）：与 loadBuildParts / loadLoadout 同一份 SQL。
	return s.loadEquipmentRows(ctx, userID)
}

func (s *Service) loadMasteryNodes(ctx context.Context, userID int64) ([]int, error) {
	// 共享件（build_parts.go）：与 loadBuildParts / loadMasteryEffect 同一份 SQL。
	return s.loadMasteryNodeRows(ctx, userID)
}

// computeRating 算构筑评分（第 6 轮起为**纯函数**：点数由调用方从
// loadBuildSnapshotFull 的 buildParts.masteryPoints 带入，不再单独查库 ——
// 每条「快照 → 评分」路径省一次 user_progress 往返）。
//
// ⚠️ 2026-10-21（P3-1）的「点数查询失败必须报错」语义由加载层
// （loadBuildParts 的合并查询）继承：吞掉会下发少了专精加成的假评分；
// 「行不存在」= 0 点是合法事实。纯函数不再返回 error —— 它没有可失败的
// 操作，恒 nil 的 error 返回只会误导调用方以为这里有查询可取消。
//
// ⚠️ 仿照 computePower 第 102 轮的先例移除了 `ctx` 与 `userID` 参数 ——
// 纯函数带 ctx 会让人以为它查库，而它其实什么都不读。
func computeRating(build map[string]any, masteryPoints int) domain.BuildRating {
	in := domain.RatingInput{}
	elements := buildElements(build)
	if skills, ok := build["skills"].(map[string]any); ok {
		elements = impactElementsFromBuild(build)
		for _, raw := range skills {
			if skill, ok := raw.(map[string]any); ok && skill["kind"] == "passive" {
				in.PassiveCount++
			}
		}
	}
	for _, elem := range elements {
		in.SkillElements = append(in.SkillElements, domain.Element(elem))
	}
	equipped, _ := build["equipment"].([]int)
	for _, id := range equipped {
		if item, ok := domain.EquipmentByID(int64(id)); ok {
			in.EquipmentElements = append(in.EquipmentElements, item.Element)
		}
	}
	if nodes, ok := build["mastery_nodes"].([]int); ok {
		in.MasteryPicked = len(nodes)
		// 第 19 轮：nodeID → family 走一次构建的映射（此前 O(picked×96) 双层循环）。
		famOf := masteryNodeFamily()
		fams := map[string]bool{}
		for _, n := range nodes {
			if fam, ok := famOf[n]; ok {
				fams[fam] = true
			}
		}
		for f := range fams {
			in.MasteryFamilies = append(in.MasteryFamilies, f)
		}
		// 把专精节点实际提供的战斗乘区填进 RatingInput。
		//
		// ⚠️ 这一段是 reaction_mult / crit / element_cap / armor 四类节点
		// 从「只写不读」变成真正生效的关键。少了它，computeAttacker 只能
		// 硬编码常量，玩家投入这些节点后战斗数值完全不变。
		//
		// EvaluateMastery 需要「全部节点定义 + 已投入的 id 集合 + 剩余点数」。
		// 评估失败时按"无加成"处理 —— 不能因为坏节点 id 就让整次结算失败。
		selected := make(map[int]bool, len(nodes))
		for _, n := range nodes {
			selected[n] = true
		}
		if eff, err := domain.EvaluateMastery(allMasteryNodes(), selected, masteryPoints); err == nil {
			in.ReactionMultBonus = eff.ReactionMultBonus
			in.ReactionMultNodes = eff.ReactionMultNodes
			in.CritBonus = eff.CritBonus
			in.ElementCapBonus = eff.ElementCapBonus
			in.ArmorBonus = eff.ArmorBonus
		}
	}
	return domain.ComputeBuildRating(in, domain.DefaultRatingWeights())
}

// computePower 是**纯函数**：只解析 build 快照里的技能等级与专精节点数，
// 交给 `domain.ComputePower` 算总战力，**不查库**。
//
// ⚠️ 第 102 轮移除了 `ctx` 与 `userID` 两个参数 —— 它们从未被使用。
//
//	原签名：func (s *Service) computePower(ctx context.Context, userID int64, build map[string]any) int64
//	函数体：不出现 ctx，也不出现 userID
//
// # 为什么这是缺陷而不只是「多余的参数」
//
// 一个带 `ctx` 的签名会让人**以为**它会查库，
// 进而假设「这个调用是可取消的」—— 而它其实不查任何库。
//
// 更实际的后果在第 101 轮已经出现过一次：`computePower` 的兄弟
// `computeRating` **确实**查库（读 `user_progress` 的专精点），
// 所以两者的签名长得一样，而行为完全不同。
// 后来的人（或后来的我）会照着 `computeRating` 的样子，
// 以为传进去的 ctx 在这里生效。
//
// # 与 computeRating 的对照（别把这两个搞混）
//
//	computeRating(ctx, userID, build) —— **查库**，需要 ctx
//	computePower(build)                   —— 纯计算，不需要
//
// `ComputePowerFor`（运营接口的包装）也因此不再需要 `ctxBackground()`，
// 它连 ctx 都不用造了。
func computePower(build map[string]any) int64 {
	in := domain.PowerInput{
		SkillLevels:   map[int]int64{},
		EquipmentLvls: map[int]int64{},
	}
	if skills, ok := build["skills"].(map[string]any); ok {
		for k, v := range skills {
			var id int
			fmt.Sscanf(k, "%d", &id)
			if m, ok := v.(map[string]any); ok {
				if lv, ok := m["level"].(int); ok {
					in.SkillLevels[id] = int64(lv)
				}
			}
		}
	}
	if nodes, ok := build["mastery_nodes"].([]int); ok {
		in.MasteryPicked = len(nodes)
	}
	return domain.ComputePower(in)
}

// ComputePowerAfterSkillUpgrade 在升级前的构筑快照基础上，把单个技能的等级
// 覆盖为 newLevel 后重算战力，省掉「升级后再 LoadMeProfile 一次」的六表查询。
//
// 依据：升级事务（UpgradeSkill）只改一个技能的 level 与钱包余额；构筑的其余
// 战力输入（其它技能等级、专精节点）在单次请求内不变，且 computePower 不读
// 装备。因此本函数与「升级后重新 LoadMeProfile + ComputePowerFor」得到完全
// 相同的战力，而且 before/after 天然来自同一份快照 —— 消除了两次独立查询
// 之间被并发升级插入而改变读数的窗口（一致性语义反而更强）。
//
// 不修改入参 build：skills 子 map 与目标技能条目都先克隆再覆盖 level，
// 调用方仍可放心用 beforeBuild 计算 power_before 及其它字段。
func ComputePowerAfterSkillUpgrade(build map[string]any, skillID int64, newLevel int) int64 {
	patched := build
	if skills, ok := build["skills"].(map[string]any); ok {
		key := fmt.Sprintf("%d", skillID)
		entry, exists := skills[key].(map[string]any)
		if !exists {
			entry = map[string]any{}
		}
		clonedSkills := make(map[string]any, len(skills)+1)
		for k, v := range skills {
			clonedSkills[k] = v
		}
		clonedEntry := make(map[string]any, len(entry))
		for k, v := range entry {
			clonedEntry[k] = v
		}
		clonedEntry["level"] = newLevel
		clonedSkills[key] = clonedEntry

		cloned := make(map[string]any, len(build))
		for k, v := range build {
			cloned[k] = v
		}
		cloned["skills"] = clonedSkills
		patched = cloned
	}
	return computePower(patched)
}

// --- 任务 ---

// TaskView 是任务展示对象。
type TaskView struct {
	ID       int            `json:"id"`
	Code     string         `json:"code"`
	Name     string         `json:"name"`
	Scope    string         `json:"scope"`
	Target   int            `json:"target"`
	Metric   string         `json:"metric"`
	Progress int            `json:"progress"`
	Reward   map[string]int `json:"reward"`
	Claimed  bool           `json:"claimed"`
	Done     bool           `json:"done"`
}

// taskConfig 是任务配置的**静态部分**（缓存用，不含 per-user 进度）。
type taskConfig struct {
	ID     int            `json:"id"`
	Code   string         `json:"code"`
	Name   string         `json:"name"`
	Scope  string         `json:"scope"`
	Target int            `json:"target"`
	Metric string         `json:"metric"`
	Reward map[string]int `json:"reward"`
	// SeasonID 只对 scope=season 有意义：该任务属于哪个赛季（其它 scope 为 NULL）。
	SeasonID *int64 `json:"season_id,omitempty"`
}

// scanTaskConfigs 是任务配置行扫描的共用段（loadTaskConfigs 与
// taskConfigsForTx 两条取数路径同一份解析，避免两处各写一份漂移）。
func scanTaskConfigs(rows pgx.Rows) ([]taskConfig, error) {
	defer rows.Close()
	out := []taskConfig{}
	for rows.Next() {
		var v taskConfig
		var rewardRaw []byte
		if err := rows.Scan(&v.ID, &v.Code, &v.Name, &v.Scope, &v.Target, &v.Metric, &rewardRaw, &v.SeasonID); err != nil {
			return nil, err
		}
		// 第 148 轮：fail-loud（AGENTS #11）。reward 是发给玩家的奖励，
		// `_ =` 会把坏 jsonb 静默吞成空奖励 —— 任务列表显示「奖励：」空白，
		// 玩家以为没奖。改报错，让坏数据在后台/客户端可见。
		if err := json.Unmarshal(rewardRaw, &v.Reward); err != nil {
			return nil, fmt.Errorf("load tasks: task %d 的 reward 非法 jsonb: %w", v.ID, err)
		}
		out = append(out, v)
	}
	return out, rows.Err()
}

// loadTaskConfigs 是任务静态配置的共享加载器（tasksCache 的 loader，
// LoadTasks 与 bumpTasks 同源 —— 第 9 轮）。
func (s *Service) loadTaskConfigs(ctx context.Context) ([]taskConfig, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id, code, name, scope, target, metric, reward, season_id
		FROM tasks WHERE enabled ORDER BY id`)
	if err != nil {
		return nil, fmt.Errorf("load tasks: %w", err)
	}
	return scanTaskConfigs(rows)
}

// taskConfigsForTx 给**事务内**的 bumpTasks 提供任务配置：
// 命中走内存；未命中用**事务自己的连接**加载并回填缓存。
//
// # 为什么不走 getOrLoad（R82 压测照出来的死锁，pool_deadlock_r82_test 守）
//
// getOrLoad 未命中时由 singleflight loader 从**池**再拿一条连接执行
// loadTaskConfigs；而 bumpTasks 一定在事务内被调用（SignIn/SettleBattle），
// 调用方手里已经占着一条池连接。并发 ≥ 池上限且缓存冷时：
// N 个事务各占一条连接（池空）→ 全部阻塞等 loader → loader 等池连接 →
// 互等。PG 侧完全看不到（等池发生在 Go 侧），表现为「库一切正常，
// 服务 503 刷屏 30~60s（cacheLoadTimeout 才解锁）」。
//
// 用事务自己的连接加载后：命中零连接、未命中零**新增**连接，
// 这条路径在结构上不可能再互等。
//
// # 代价（如实记录）
//
// 放弃 singleflight 的「惊群压一次」：TTL 边界上多个事务会各查一次
// tasks 表（12 行静态表、亚毫秒）——第 9 轮引入缓存前本来就是这个成本，
// 每分钟最多一次，可忽略。回填是幂等覆盖写（同一份静态配置）。
// LoadTasks（读路径，无事务）仍走 getOrLoad，不受影响。
func (s *Service) taskConfigsForTx(ctx context.Context, tx pgx.Tx, now time.Time) ([]taskConfig, error) {
	if v, ok := s.tasksCache.get(now, s.Cfg().TasksCacheTTL); ok {
		return v, nil
	}
	rows, err := tx.Query(ctx, `
		SELECT id, code, name, scope, target, metric, reward, season_id
		FROM tasks WHERE enabled ORDER BY id`)
	if err != nil {
		return nil, fmt.Errorf("load tasks: %w", err)
	}
	out, err := scanTaskConfigs(rows)
	if err != nil {
		return nil, err
	}
	s.tasksCache.put(out, now)
	return out, nil
}

// LoadTasks 返回指定周期的任务列表。
//
// ⚠️ **禁止在事务作用域内调用**（DB.Tx 闭包及其下游）：本方法经
// tasksCache.getOrLoad 取配置，未命中时 loader 要从池再取一条连接，
// 与事务持有的连接互等死锁（R82/R83；静态守卫 tx_pool_guard_test 会拦）。
// 事务内要读任务配置走 taskConfigsForTx（命中走内存、未命中用 tx 加载）。
func (s *Service) LoadTasks(ctx context.Context, userID int64, scope string) ([]TaskView, error) {
	season, err := s.CurrentSeason(ctx)
	if err != nil {
		return nil, err
	}
	day, ok := taskPeriodStart(nowFunc(), scope, season)
	if !ok {
		// 无启用赛季：赛季任务返回空列表（不是 404/500）。其它 scope 的 ok 恒为 true。
		return []TaskView{}, nil
	}

	// 2026-10-31（新一轮第 8 轮）：任务配置**静态部分**走 TTL 缓存。
	//
	// 原查询每次把整张 `tasks` 配置表（seeder 纯静态、无后台修改入口）
	// 与 `user_tasks` LEFT JOIN 一起查。任务页（签到/任务/兑换同页）是
	// 每日高频打开的页面，配置部分每次重查是浪费。
	// 拆成「缓存任务配置 + 一条按 user+day 查进度」再合并，
	// 响应形状与排序（按 id）保持不变。
	//
	// ⚠️ 静态列表缓存的是 `taskConfig`（无 Progress/Claimed），
	// per-user 进度绝不缓存。
	configs, err := s.tasksCache.getOrLoad(ctx, time.Now(), s.Cfg().TasksCacheTTL, s.loadTaskConfigs)
	if err != nil {
		return nil, err
	}
	// R66：缓存里的 `Reward` 是 map，与所有并发请求共享。`TaskView` 会把它
	// 原样带进响应，所以先克隆；否则调用方对响应做任何就地改写都会写缓存，
	// 与别人的读取并发时是 fatal（R64 的 /admin/economy 同类问题）。
	configs = cloneTaskConfigs(configs)

	// 玩家当日进度：一条查询（走 idx_user_tasks_date）。
	type userTask struct {
		progress int
		claimed  bool
	}
	progressByTask := map[int]userTask{}
	rows, err := s.pool.Query(ctx,
		`SELECT task_id, progress, claimed_at IS NOT NULL
		 FROM user_tasks WHERE user_id = $1 AND task_date = $2`,
		userID, day)
	if err != nil {
		return nil, fmt.Errorf("load user tasks: %w", err)
	}
	defer rows.Close()
	for rows.Next() {
		var taskID, prog int
		var claimed bool
		if err := rows.Scan(&taskID, &prog, &claimed); err != nil {
			return nil, fmt.Errorf("scan user tasks: %w", err)
		}
		progressByTask[taskID] = userTask{progress: prog, claimed: claimed}
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("scan user tasks: %w", err)
	}

	var out []TaskView
	for _, t := range configs {
		if t.Scope != scope {
			continue
		}
		// 赛季任务只算当前赛季的：旧赛季任务既不展示、也不拿本赛季进度。
		if scope == "season" && (season == nil || t.SeasonID == nil || *t.SeasonID != season.ID) {
			continue
		}
		up := progressByTask[t.ID]
		v := TaskView{
			ID:       t.ID,
			Code:     t.Code,
			Name:     t.Name,
			Scope:    t.Scope,
			Target:   t.Target,
			Metric:   t.Metric,
			Reward:   t.Reward,
			Progress: up.progress,
			Claimed:  up.claimed,
		}
		v.Done = v.Progress >= v.Target
		out = append(out, v)
	}
	return out, nil
}

// LevelStars 返回玩家每关的历史最好星级（结算时 GREATEST 落库，见 SettleBattle）。
// 客户端选关页的星数与「已通关」标记以此为准；从未结算的关卡不出现在结果里。
func (s *Service) LevelStars(ctx context.Context, userID int64) (map[int]int, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT level_id, stars FROM level_stars WHERE user_id = $1`, userID)
	if err != nil {
		return nil, fmt.Errorf("load level stars: %w", err)
	}
	defer rows.Close()

	out := make(map[int]int)
	for rows.Next() {
		var lvl, st int
		if err := rows.Scan(&lvl, &st); err != nil {
			return nil, err
		}
		out[lvl] = st
	}
	return out, rows.Err()
}

// bumpTasks 按指标累加任务进度。周期内的同一任务只保留最大值，
// 避免反复战斗把累计型任务刷爆。
//
// # 任务配置来自缓存（第 9 轮）；R82 起改走 taskConfigsForTx
//
// tasks 是 seeder 写入的静态配置（无后台修改入口），此前**每次结算都在
// 事务内**查一遍 `tasks` 表 —— 不只是一条往返，还把事务与行锁的持有时间
// 一起拉长（结算是最热的写路径）。配置改走 tasksCache（与 LoadTasks 同一
// 份 loader），结算路径的这条查询归零；TTL 内的缓存与库不一致的窗口由
// TasksCacheTTL 界定，与任务页的口径相同。
//
// ⚠️ R82：本函数**不**用 getOrLoad（singleflight loader 要从池再拿一条
// 连接，而调用方手里已经占着一条 —— 并发 ≥ 池上限且缓存冷时互等死锁，
// 见 taskConfigsForTx 的注释与 pool_deadlock_r82_test）。命中走内存、
// 未命中用事务自己的连接加载，结构上不可能再互等。
//
// # upsert 按 id 升序固定锁序
//
// 原实现的写入顺序来自无 ORDER BY 的查询（任意顺序）。并发结算下，
// 不同顺序的 user_tasks 行锁获取是死锁窗口 —— 按 id 升序写把它关掉。
//
// # R147：11 次 upsert 往返收敛成 1 次
//
// 改前：命中 N 个任务 → N 次 `tx.Exec`（每个任务一次往返）。
// 实测 c=8 的 tx_tasks 段落 11.7ms 里 SQL 只占 ~0.4ms（11 × 0.035ms），
// 剩下的是往返次数与连接池调度 —— 单纯给 SQL 加索引/加直方图解决不了。
//
// 改后：**一条**多行 `INSERT ... SELECT FROM unnest(...)`，
// 把 (task_id, task_date, progress, cap) 作为对齐数组一次发完；
// 往返 11 → 1，SQL 语义逐行等价（见下方 CASE）。
//
// 为什么不是简单的一条 VALUES：成就与普通任务的冲突更新语义不同
// （GREATEST vs LEAST(cap, …)），而 `ON CONFLICT DO UPDATE` 里
// `EXCLUDED` 只暴露目标表的列 —— `cap` 不是 user_tasks 的列，
// 拿不到。所以 cap 走参数数组 `$5`，用 `array_position($2, task_id)`
// 在 SET 里按 id 对齐取回。SQL 里只多一次 O(n) 的数组查找（n≈11），
// 相比省掉的 10 次往返可以忽略。
//
// `cap = NULL` 表示成就类（GREATEST，允许 progress 超过 target，
// 因为它是「历史最高关号」这类最大值）；非 NULL 表示日/周类
// （累加后按 target 截断）。
//
// ⚠️ **INSERT 路径仍写原始 value**（不做 target 截断）—— 与改前一致，
// 由 achievement_target_test / coverage_final_test 守着。
//
// ⚠️ **ORDER BY ord 不是装饰**：它保证多行 upsert 的行锁获取顺序
// 仍是 task_id 升序（数组按 id 升序构造），锁序契约不因合并而改变。
func (s *Service) bumpTasks(ctx context.Context, tx pgx.Tx, userID int64, deltas map[string]int64, now time.Time) error {
	if len(deltas) == 0 {
		return nil
	}
	configs, err := s.taskConfigsForTx(ctx, tx, time.Now())
	if err != nil {
		return fmt.Errorf("query tasks: %w", err)
	}

	type taskRow struct {
		id, target int
		scope      string
		metric     string
		seasonID   *int64
	}
	// 缓存里全是 enabled 任务，按指标筛出命中的并升序排列。
	hits := make([]taskRow, 0, len(deltas))
	for _, c := range configs {
		if _, ok := deltas[c.Metric]; ok {
			hits = append(hits, taskRow{
				id: c.ID, target: c.Target, scope: c.Scope, metric: c.Metric, seasonID: c.SeasonID})
		}
	}
	sort.Slice(hits, func(i, j int) bool { return hits[i].id < hits[j].id })
	if len(hits) == 0 {
		return nil
	}

	// 四个数组严格按同一顺序对齐（ORDER BY ord 依赖这个顺序）。
	// 值用 int64：与调用方传入的 int64 零转换，避免 2^31 以上静默溢出
	// （旧实现也是 int64 直接落 int 列，超界由 PG 报 integer out of range）。
	ids := make([]int32, 0, len(hits))
	dates := make([]time.Time, 0, len(hits))
	values := make([]int64, 0, len(hits))
	caps := make([]*int64, 0, len(hits))
	allAchievement := true
	var season *Season
	for _, t := range hits {
		if t.scope == "season" {
			seasons, err := s.seasonsForTx(ctx, tx, now)
			if err != nil {
				return err
			}
			season, _ = seasonWindow(now, seasons)
			break
		}
	}
	for _, t := range hits {
		date, ok := taskPeriodStart(now, t.scope, season)
		if !ok {
			continue // 无启用赛季：不记赛季进度（其它 scope 的 ok 恒为 true）
		}
		// 旧赛季任务不拿本赛季进度。
		if t.scope == "season" && (season == nil || t.seasonID == nil || *t.seasonID != season.ID) {
			continue
		}
		// 累计型指标取"当前值"，单局型取"本局增量"
		ids = append(ids, int32(t.id))
		dates = append(dates, date)
		values = append(values, deltas[t.metric])
		if t.scope == "achievement" {
			caps = append(caps, nil) // NULL = 成就：GREATEST
		} else {
			c := int64(t.target)
			caps = append(caps, &c) // 日/周：LEAST(cap, …)
			allAchievement = false
		}
	}
	if len(ids) == 0 {
		return nil
	}

	if _, err := tx.Exec(ctx, `
		INSERT INTO user_tasks (user_id, task_id, task_date, progress)
		SELECT $1, u.task_id, u.task_date, u.progress
		FROM unnest($2::int[], $3::date[], $4::bigint[]) WITH ORDINALITY
		     AS u(task_id, task_date, progress, ord)
		ORDER BY u.ord
		ON CONFLICT (user_id, task_id, task_date) DO UPDATE SET
		  progress = CASE
		    WHEN ($5::bigint[])[array_position($2::int[], user_tasks.task_id)] IS NULL
		      THEN GREATEST(user_tasks.progress, EXCLUDED.progress)
		    ELSE LEAST(($5::bigint[])[array_position($2::int[], user_tasks.task_id)],
		               GREATEST(user_tasks.progress, user_tasks.progress + EXCLUDED.progress))
		  END`,
		userID, ids, dates, values, caps); err != nil {
		// 文案保持 "bump achievement" / "bump task" 两种前缀：
		// coverage_final_test 用前者定位「只命中成就类」时的失败。
		// 合并成一条语句后无法再逐任务归因，故用首行 id + 集合性质标注。
		if allAchievement {
			return fmt.Errorf("bump achievement %d: %w", ids[0], err)
		}
		return fmt.Errorf("bump task %d: %w", ids[0], err)
	}
	return nil
}

// ClaimTask 领取任务奖励。
//
// # ⚠️ 第 76 轮：周任务此前**永远领不到**
//
// 原来的 JOIN 把 `task_date` 写死成 `periodStart(now, "daily")`：
//
//	LEFT JOIN user_tasks ut
//	       ON ut.task_id = t.id AND ut.user_id = $1
//	      AND ut.task_date = periodStart(time.Now(), "daily")   ← 写死 daily
//
// 而 `bumpTasks` 记进度时用的是**任务自己的 scope**：
//
//	day := periodStart(now, t.scope)     ← weekly 就是本周一
//
// 于是周任务的进度行 `task_date = 本周一`，
// 而 ClaimTask 去找 `task_date = 今天零点` → 找不到 → `COALESCE(progress,0) = 0`
// → `progress < target` → 报「任务未完成（0/N）」，**一次都领不到**。
//
// 更坏的是它**看起来是能领的**：`LoadTasks(ctx, uid, "weekly")`
// 用的是 `periodStart(now, scope)`（正确），所以 UI 上那个周任务
// 显示 progress = target、可领取 —— 点下去报「未完成」。
//
// # 为什么改成两步查，而不是把 scope 塞进 SQL
//
// SQL 里算周期起点就要复制一份「周日是 0、转成 1..7」的规则 ——
// 那是 Go 的 `periodStart`，复制过去就是**第二份实现**。
// 而本项目已经吃过一次同型的亏：
// `fixed.ts` 与 `damage.go` 的「逐行等价」声明（README 记的跨端一致 ≠ 两端都对）。
//
// 所以周期起点仍然只在 Go 里算一次：
// 先查任务定义（拿到 scope），再按 scope 算 `day`，最后查玩家进度。
// 两步在同一个事务里，互斥点仍是下面那个条件 UPDATE 的 RowsAffected。
func (s *Service) ClaimTask(ctx context.Context, userID int64, taskID int) (map[string]int64, error) {
	var out map[string]int64
	err := s.DB.Tx(ctx, func(tx pgx.Tx) error {
		// 第一步：任务定义。scope 必须在 Go 里先拿到才能算周期起点。
		var scope string
		var target int
		var rewardRaw []byte
		var seasonID *int64
		err := tx.QueryRow(ctx,
			`SELECT scope, target, reward, season_id FROM tasks WHERE id = $1 AND enabled`, taskID).
			Scan(&scope, &target, &rewardRaw, &seasonID)
		if errors.Is(err, pgx.ErrNoRows) {
			return fmt.Errorf("%w: task %d", ErrNotFound, taskID)
		}
		if err != nil {
			return err
		}
		// 事务内读赛季（命中内存；未命中用事务自己的连接，不抢池）。
		seasons, err := s.seasonsForTx(ctx, tx, nowFunc())
		if err != nil {
			return err
		}
		season, _ := seasonWindow(nowFunc(), seasons)
		day, ok := taskPeriodStart(nowFunc(), scope, season)
		if !ok {
			return fmt.Errorf("%w: task %d", ErrNotFound, taskID)
		}
		if scope == "season" && (season == nil || seasonID == nil || *seasonID != season.ID) {
			return fmt.Errorf("%w: task %d", ErrNotFound, taskID)
		}

		// 第二步：玩家在本周期的进度。
		// 没有行 = 还没开始做（progress 0，未领取）——
		// 原来的 LEFT JOIN + COALESCE 表达的就是这件事，这里显式处理。
		var progress int
		var claimedAt *time.Time
		err = tx.QueryRow(ctx,
			`SELECT progress, claimed_at FROM user_tasks
			  WHERE user_id = $1 AND task_id = $2 AND task_date = $3`,
			userID, taskID, day).Scan(&progress, &claimedAt)
		switch {
		case errors.Is(err, pgx.ErrNoRows):
			progress, claimedAt = 0, nil
		case err != nil:
			return err
		}

		if claimedAt != nil {
			return fmt.Errorf("%w: 奖励已领取", ErrForbidden)
		}
		if progress < target {
			return fmt.Errorf("%w: 任务未完成（%d/%d）", ErrForbidden, progress, target)
		}
		var reward map[string]int
		if err := json.Unmarshal(rewardRaw, &reward); err != nil {
			return err
		}
		tag, err := tx.Exec(ctx,
			`UPDATE user_tasks SET claimed_at = now()
			 WHERE user_id = $1 AND task_id = $2 AND task_date = $3 AND claimed_at IS NULL`,
			userID, taskID, day)
		if err != nil {
			return err
		}
		// ⚠️ 必须检查 RowsAffected。
		// 上面的 `claimedAt != nil` 预检在并发下是无效的：
		// 多个请求可能都在彼此提交前读到"未领取"，然后全部通过预检。
		// 条件 UPDATE 才是真正的互斥点 —— 并发时只有一方匹配到行，
		// 其余的 RowsAffected 为 0。若不检查就会各自 grantWallet，
		// 把奖励发放任意倍数。
		// 同一文件 SettleBattle 认领 battle_token 时就是正确写法。
		if tag.RowsAffected() == 0 {
			return fmt.Errorf("%w: 奖励已领取", ErrForbidden)
		}
		deltas := map[string]int64{}
		for k, v := range reward {
			deltas[k] = int64(v)
		}
		if err := s.grantWallet(ctx, tx, userID, deltas, "task_reward", int64(taskID)); err != nil {
			return err
		}
		out = deltas
		return nil
	})
	return out, err
}

// achievementEpoch 是「成就」这一 scope 的**哨兵日期**（第 93 轮）。
//
// # 为什么需要一个哨兵
//
// `user_tasks` 的主键是 `(user_id, task_id, task_date)` ——
// 每条进度记录都**按周期分行**。
//
// 而 `periodStart(now, "achievement")` 原先落到 `default` 分支，
// 也就是**今天零点**。于是成就也成了「每天一行新记录」：
//
//	今天：progress = 20，claimed_at = NULL  → 领取，写 claimed_at
//	明天：**新的一行**，progress = 20，claimed_at = **NULL**
//
// 而 `ClaimTask` 同样只查 `periodStart(now, scope)`（即「今天那一行」），
// 于是明天再玩一次就能**再领一次**。
//
// # 实测口径：修复前 `ach_reach_20`（60 钻）可每天重复领取
//
// 修复前我跑过一次探针，结论写的是「跨日期领取被拒」—— **那是错的**。
// 探针手工插了「明天」的行，但 `ClaimTask` 读的是**今天**的行
// （它内部自己算 `periodStart(time.Now(), scope)`，不接受传入日期），
// 于是读到的是昨天已领取的那一行 → 被拒。
// **探针没有制造出「明天」，它只是又查了一次今天。**
//
// 用固定哨兵日期之后：一个用户对每条成就**永远只有一行**，
// `GREATEST` 累计成终身进度，`claimed_at` 一旦写入就永久生效。
//
// 选 1970-01-01 而不是别的常量：它是 DATE 列能表达的下界附近，
// 不会与任何真实日期撞上，且一眼可读。
var achievementEpoch = time.Date(1970, 1, 1, 0, 0, 0, 0, time.UTC)

// TaskScopes 是任务周期的**全部**合法取值 —— 本包与 HTTP 层共用同一份来源。
//
// # 为什么放在这里而不是 handler 里
//
// handler 若自己写一份 `map[string]bool{"daily":…}`，
// 它就会和 `periodStart` 的 switch、和 `bumpTasks` 里的
// `if t.scope == "achievement"` **各自漂移** ——
// 这正是本仓库 `adminUpdateLevel` 里 `id > 100` 那种
// 「硬编码常量复制了一份 `domain.TotalLevels`」的老毛病。
//
// 有了这一份：
//
//   - `periodStart` 的 switch 可以被守卫逐项对拍（第 106 轮）
//   - HTTP 层校验直接复用
//   - **种子数据新增第四种 scope 时能被抓到**（对 `tasks` 表做 DISTINCT）
//
// ⚠️ 它与 `tasks.scope` 列的取值必须一致。
// `TestTaskScopeListMatchesSeedData` 会把两边的差集直接打出来。
// "season"（t369）是赛季任务：周期起点是该赛季首日，由 taskPeriodStart 解析
// （见 season.go）而不是 periodStart 的纯函数分支。
var TaskScopes = []string{"daily", "weekly", "achievement", "season"}

// ValidTaskScope 判断 scope 是否是合法的任务周期。
func ValidTaskScope(scope string) bool {
	for _, v := range TaskScopes {
		if v == scope {
			return true
		}
	}
	return false
}

// nowFunc 是服务端「当前时间」的唯一来源。
//
// 默认是 time.Now，生产行为与此前完全一致。
// 测试可以通过覆盖它来固定时钟（例如把周一的边界条件变成可重复的场景），
// 而不必改任何业务函数的签名 —— 这是「可测性」的最小侵入点。
//
// ⚠️ 所有决定「今天几号」的路径都必须走它（LoadTasks / ClaimTask /
// bumpTasks / SettleBattle / SignIn / 商城限购 / 挑战次数）。
// R92 之前签到与商城直接调 time.Now()，于是「可注入时钟」只在任务路径成立，
// 无法在错算窗口里对签到做请求级验证。
var nowFunc = time.Now

func periodStart(t time.Time, scope string) time.Time {
	// ⚠️ 这里的 case 必须覆盖 `TaskScopes` 的每一项。
	//    `TestPeriodStartHandlesEveryKnownScope` 会逐项对拍：
	//    给 `TaskScopes` 加一项却忘了加 case，它会红。
	switch scope {
	case "achievement":
		// 终身累计，不按天分行。理由见 achievementEpoch 的注释。
		return achievementEpoch
	}
	// ⚠️ R92：先把时刻换算到**业务时区**，再截断到自然日。
	//
	// 改前这里是 `t.Location()` —— 也就是宿主机时区 `time.Local`。
	// 生产容器 TZ 未设时是 UTC，于是「今天」在北京时间 08:00 翻页，
	// 而运营看板（PG 会话时区 Asia/Shanghai）按北京 00:00 翻页。
	// 两者在北京 00:00–08:00 相差一天：签到/每日限购/挑战次数
	// 在该窗口内可对同一个自然日各做两轮。
	lt := t.In(businessLocation)
	d := time.Date(lt.Year(), lt.Month(), lt.Day(), 0, 0, 0, 0, businessLocation)
	switch scope {
	case "weekly":
		weekday := int(d.Weekday())
		if weekday == 0 {
			weekday = 7 // Go 的周日是 0，转成 1..7
		}
		return d.AddDate(0, 0, -(weekday - 1))
	case "season":
		// ⚠️ periodStart 是纯函数，不知道当前赛季；赛季任务的调用方必须用
		// taskPeriodStart(now, scope, season)（season.go）。这里按业务日零点
		// 回退，只为保持「任何 scope 都返回非零、不 panic」的既有契约。
		return d
	default:
		return d
	}
}

// ErrReplaySkillsMismatch 表示上报的技能槽配置与服务端按构筑重算的结果不符。
//
// 抓的是：伪造底伤（等价于假报技能等级 —— 等级必须烘进底伤）、
// 上报一套与 `user_skill_slots` 不同的技能、槽位错位。
//
// ⚠️ 与「`replay_hash` 对不上」不同：那个算不出来（它含战斗中选卡的 buff），
// 所以这是目前**唯一**能廉价抓到的技能侧伪造。攻方系数仍然抓不到。
var ErrReplaySkillsMismatch = errors.New("回放技能配置与构筑不符")

// 重算本局应上报的回放前缀 S 段（第 56 轮）。
//
// ## 数据来源：`skills` 表，不是 `domain.SeedSkills`
//
// 我第一版用的是 `domain.SeedSkills`，**这是错的**，而且错法很隐蔽：
//
// 客户端的技能内容是**服务端从库里下发**的（见 `miniapp/src/api/client.ts`
// 的 `skills` + `composite_skills`）。也就是说，客户端烘进底伤用的
// `def.base_damage` 就是 `skills` 表里的那一行。
//
// 而 `skills` 表**允许与 `domain.SeedSkills` 不一致** —— 运营后台的
// `PUT /admin/skills/:id` 就是为了改它。两者一旦不同：
//
//   - 客户端上报的是 DB 里的底伤
//   - 重算用的是 Go 常量里的底伤
//     → **所有合法玩家的每一局都被判成作弊**
//
// 这不是假想：开发库当前就是漂的（`skills` 表 42 行 = 24 基础 + 18 复合，
// 且基础技能 1 的底伤已被改成 33 而常量仍是 100 —— 管理端测试没还原）。
// 全量跑测试时这条重算立刻失配，就是这么发现的。
//
// 复合技能也在同一张 `skills` 表里（`seedSkills` 把 `SeedSkills` 与
// `SeedCompositeSkills` 一起写入），所以按 id 查一张表就够了。
//
// ## 与客户端的对应关系
//
// 客户端在 `equippedFromSnapshot` 里用 `DEFAULT_SKILL_RULES` 烘等级，
// 这里用 `domain.DefaultSkillRules()`。两者必须相同 ——
// `TestSkillRulesMatchServerContract` 守着这条。
// 若哪天服务端改了 `SkillLevelCoefPermille` 而客户端默认值没跟着改，
// 这里会开始拒绝**所有合法对局**。
func (s *Service) replaySkillsSegment(ctx context.Context, userID int64) (string, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT sl.slot, sl.skill_id, s.base_damage, s.apply_stacks, s.heat_cost,
		        COALESCE(us.level, 1)
		   FROM user_skill_slots sl
		   JOIN skills s ON s.id = sl.skill_id
		   LEFT JOIN user_skills us
		          ON us.skill_id = sl.skill_id AND us.user_id = sl.user_id
		  WHERE sl.user_id = $1`,
		userID,
	)
	if err != nil {
		return "", fmt.Errorf("query equipped skills: %w", err)
	}
	defer rows.Close()

	rules := domain.DefaultSkillRules()
	items := make([]domain.ReplaySkillSlot, 0, domain.BaseSkillSlots)
	for rows.Next() {
		var slot, skillID, level int
		var base, stacks, heat int64
		if err := rows.Scan(&slot, &skillID, &base, &stacks, &heat, &level); err != nil {
			return "", fmt.Errorf("scan equipped skill: %w", err)
		}
		items = append(items, domain.ReplaySkillSlot{
			Slot:        slot,
			SkillID:     skillID,
			BaseDamage:  domain.SkillBaseDamageAtLevel(rules, base, level),
			ApplyStacks: stacks,
			HeatCost:    heat,
		})
	}
	if err := rows.Err(); err != nil {
		return "", fmt.Errorf("iterate equipped skills: %w", err)
	}
	return domain.ReplaySkillsSegment(items), nil
}
