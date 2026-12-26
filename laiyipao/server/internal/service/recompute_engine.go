// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 整局引擎重算的结算侧接线（R1，第 87 轮）。
//
// # 这条路径解决什么
//
// `replay_skills`（S 段）只能证明「技能槽配置没被改」，证明不了战斗过程。
// 引擎移植完成后（`domain/replay.go`），服务端可以拿存档里的
// `build_snapshot` + `card_picks` + `seed` **把整局重跑一遍**，
// 与上报的 `replay_hash` 逐位比对 —— 这才把「可刷分」收敛成「不符即拒发」。
//
// # 为什么单独一个文件而不是塞进 game.go
//
// `SettleBattle` 已经 200+ 行，里面那段 S 段校验就占了 45 行。
// 再塞 60 行进去会让「结算的主流程」完全读不下去。
// 抽成方法还有个实际好处：它可以被**单独**测 —— 第二、三组用例
// （重复结算、快照不可用）直接打这个方法，不必拉起整条结算链。
//
// # ⚠️ 三种结果必须严格区分
//
// `domain.Replay` 的 `Err` 与 `Matched=false` 绝不能混为一谈，
// 混了就会把「我算不出来」报成「玩家作弊」——
// 而那会让一个真实 bug 被误判成攻击事件，进而触发熔断、批量误伤诚实玩家。
//
//	Err != nil   算不出来（缺关卡/缺构筑/种子非法）  -> **放行**，计 cannotRun
//	Matched      算出来了且一致                        -> 放行，计 verified
//	!Matched     算出来了但不一致                      -> 台账 + 闸门，可能拒发

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"sync/atomic"

	"github.com/laiyipao/server/internal/domain"
)

// RecomputeEngineVersionWholeBattle 是整局引擎重算的版本标识。
//
// 台账里必须能区分「哪个引擎判的不符」。skills-only 与 whole-battle
// 的语义完全不同：前者是「上报值与同一份 DB 数据不符」，
// 后者是「我方引擎与客户端引擎对同一局给出了不同结果」——
// 后者可能是引擎漂移，所以它有熔断而前者没有（见 RecomputeScope 的注释）。
// v1 → v2（t41）：反应溅射从「resolveHit 的 0.4 权重 + 暴击」改为纯函数
// 直落 25%，整局 replay_hash 会变。v1 台账保留原样用于历史对账；
// 兼容窗口内不对旧 hash 放宽 enforce / I-6，新对局一律记 v2。
// v2 → v3（R660）：关卡来源从纯生成器改为 levels 表权威。运营改表后，
// 客户端按表关卡打、服务端也按表关卡重算，replay_hash 会与 v2 时代不同。
// 旧 v2 台账保留原样用于历史对账；不对旧 hash 放宽 enforce / I-6，
// 新对局一律记 v3。
const RecomputeEngineVersionWholeBattle = "whole-battle/v3"

// ⚠️ 这里**不**新声明一个 `ErrReplayHashMismatch` 哨兵。
//
// 整局重算的不符与 S 段的不符在 HTTP 层是**同一类拒绝**（都是「上报不可信」
// 家族，都该回 422），所以 `errors.Is(err, ErrReplaySkillsMismatch)` 已经
// 能正确分类。
//
// 新增一个几乎同义的哨兵会踩到 sentinel_classification_test.go 那道守卫
// （`sentinelNames` 登记表与源码声明数必须相等），而它的注释明写着
// 「不要往清单里加临时项，否则这道守卫会失效」。
//
// 两者真正的区别——「哪个引擎判的」——已经由台账的 `mismatched_fields`
// 与 `engine_version` 两列承载，那才是它该在的地方。

// recomputeEngine 用存档里的输入重跑整局，比对 replay_hash。
//
// 返回非 nil 表示**拒绝发奖**。其余所有情况都放行 ——
// 包括「算不出来」，因为那是我们自己的问题而不是玩家的。
//
// buildRaw 传的是写库用的那份 JSON（`marshalJSON(buildSnapshot)` 的结果），
// 而不是 map 本身：那条路径保证了两端的字段名、类型、缺省值完全一致，
// 而 map → struct 的手工转换会在每个字段上多一个出错点。
//
// 返回值：核验通过时是引擎算出的统计（结算据此钳制星级与掉落，t269/F1：
// score 余量只容忍噪声，不得换来更高星档）；未核验（空哈希、算不出来、
// 不一致）时为 nil。
func (s *Service) recomputeEngine(
	ctx context.Context,
	userID int64,
	tok domain.BattleToken,
	gl domain.GeneratedLevel,
	buildRaw []byte,
	in domain.SettleInput,
) (*domain.ReplayStats, error) {
	// ── 空 replay_hash：enforce 档 fail-closed（t126 / H-1）──
	//
	// 没有哈希就没有任何可验证的东西：结算里的 result / kills / score
	// 全部来自客户端，空哈希等于跳过整条引擎重算。
	// 所以 enforce 档必须拒绝，而不是当「老客户端」放行。
	//
	// shadow / off 档只计数并告警（这两档本来就不拒发）：
	// 不写台账是刻意的 —— 空哈希不是「算出来的不符」，
	// 写进 settle_recomputes 会污染不符率，攻击者还能刷它来稀释
	// 或触发熔断。
	if in.ReplayHash == "" {
		atomic.AddInt64(&s.recomputeSkipped, 1)
		mode, enforce := s.recomputeVerdict(ctx, ScopeEngine)
		if enforce {
			return nil, fmt.Errorf(
				"%w：缺少 replay_hash，enforce 档拒绝无法验真的结算", ErrReplaySkillsMismatch)
		}
		fmt.Fprintf(os.Stderr,
			"[recompute] 缺少 replay_hash，mode=%s 放行（user=%d, level=%d）\n",
			mode, userID, tok.LevelID)
		return nil, nil
	}

	// 快照解不出来 → 放行。它是「我方数据不完整」，不是「上报不可信」。
	var build domain.BuildSnapshot
	if err := json.Unmarshal(buildRaw, &build); err != nil {
		atomic.AddInt64(&s.recomputeCannotRun, 1)
		fmt.Fprintf(os.Stderr,
			"[recompute] build_snapshot 解码失败，放行本局（mode 不适用，user=%d, level=%d, err=%v）\n",
			userID, tok.LevelID, err)
		return nil, nil
	}

	// 复活局：客户端把 ReviveExtraBaseHP 计进 replay_hash 的 |X 段，
	// 重算必须同口径，否则合法复活局哈希必然不符（第 40 轮）。
	// tok.Revived 是权威来源（与 ValidateSettle 抬高 hp_left 上界同源）。
	var extraBaseHp int64
	if tok.Revived {
		extraBaseHp = domain.ReviveExtraBaseHP(gl)
	}
	outcome := domain.ReplayWithExtraBaseHp(
		gl, build, fmt.Sprintf("%d", tok.Seed), in.CardPicks, in.ReplayHash,
		domain.EnemiesByID(), domain.SkillsByID(), s.gameConfig(ctx).ScoreRules, extraBaseHp,
	)

	// ⚠️ 这三行顺序不能换：Err 必须先判。
	//   `Matched == false` 在 Err != nil 时同样成立，先判 Matched
	//   会把「算不出来」当成「不一致」—— 正是本文件开头警告的那件事。
	if outcome.Err != nil {
		atomic.AddInt64(&s.recomputeCannotRun, 1)
		fmt.Fprintf(os.Stderr,
			"[recompute] 整局重算跑不起来，放行本局（user=%d, level=%d, err=%v）\n",
			userID, tok.LevelID, outcome.Err)
		return nil, nil
	}

	if outcome.Matched {
		// 哈希一致只证明「事件流一致」，不证明「上报的战绩数字来自这一局」。
		//
		// ⚠️ 这是 H-1：kills/leaked/hp/score/duration 全部来自客户端，
		// 而它们决定掉落、星级、胜利、任务进度与 max_stage 解锁。
		// 重算已经把真实值算出来了（outcome.Stats），不比对就等于白算。
		if mism := replayStatsMismatches(in, outcome.Stats); len(mism) > 0 {
			statsErr := fmt.Errorf(
				"%w：上报战绩与重算不符（%s）\n"+
					"上报 kills=%d leaked=%d hp=%d reactions=%d score=%d duration=%dms\n"+
					"重算 kills=%d leaked=%d hp=%d reactions=%d score=%d duration=%dms",
				ErrReplaySkillsMismatch, strings.Join(mism, "、"),
				in.Kills, in.Leaked, in.HPLeft, in.Reactions, in.Score, in.DurationMs,
				outcome.Stats.Kills, outcome.Stats.Leaked, outcome.Stats.HPLeft,
				outcome.Stats.Reactions, outcome.Stats.Score, outcome.Stats.DurationMs)
			if err := s.recordWholeBattleMismatch(ctx, userID, tok, in, outcome, mism, statsErr); err != nil {
				return nil, err
			}
			return nil, nil
		}
		atomic.AddInt64(&s.recomputeVerified, 1)
		stats := outcome.Stats
		return &stats, nil
	}

	// ── 到这里才是「算出来了但不一致」──
	mismatch := fmt.Errorf(
		"%w：重放哈希与重算不符\n上报 %q\n重算 %q",
		ErrReplaySkillsMismatch, in.ReplayHash, outcome.ComputedHash)
	if err := s.recordWholeBattleMismatch(ctx, userID, tok, in, outcome,
		[]string{"replay_hash"}, mismatch); err != nil {
		return nil, err
	}
	return nil, nil
}

// recordWholeBattleMismatch 把一次整局重算不符写进台账，并按闸门决定是否拒发。
//
// 两条不符路径（哈希不符 / 哈希相符但战绩不符）共用它：
// 台账字段、熔断口径与日志必须完全一致，否则「哪个引擎判的」
// 又会散落在两处实现里。
func (s *Service) recordWholeBattleMismatch(
	ctx context.Context,
	userID int64,
	tok domain.BattleToken,
	in domain.SettleInput,
	outcome domain.ReplayOutcome,
	fields []string,
	mismatch error,
) error {
	atomic.AddInt64(&s.recomputeMismatch, 1)

	// 台账先行 —— 与 S 段同一条路径、同一张表、同一套熔断。
	//
	// ⚠️ battle_id 记 0：拒绝发生在写战报**之前**，此时还没有战报 id。
	mode, enforce := s.recomputeVerdict(ctx, ScopeEngine)
	s.RecordRecompute(ctx, RecomputeRecord{
		BattleID:             0,
		UserID:               userID,
		LevelID:              tok.LevelID,
		ReportedScore:        in.Score,
		ReportedKills:        in.Kills,
		ReportedDurationMs:   in.DurationMs,
		ReportedHash:         in.ReplayHash,
		RecomputedHash:       outcome.ComputedHash,
		RecomputedScore:      outcome.Stats.Score,
		RecomputedKills:      int(outcome.Stats.Kills),
		RecomputedDurationMs: int(outcome.Stats.DurationMs),
		HasRecomputed:        true,
		MismatchedFields:     fields,
		Mode:                 mode,
		Rejected:             enforce,
		EngineVersion:        RecomputeEngineVersionWholeBattle,
	})

	if enforce {
		return mismatch
	}
	// 非 enforce 档（off / shadow / 熔断后）：只记录，继续正常发奖。
	fmt.Fprintf(os.Stderr,
		"[recompute] 整局重算不符但未拒发（mode=%s, user=%d, level=%d, fields=%s, reported=%s, recomputed=%s）\n",
		mode, userID, tok.LevelID, strings.Join(fields, "、"), in.ReplayHash, outcome.ComputedHash)
	return nil
}

// replayStatsMismatches 比对上报战绩与重算统计，返回不符字段名。
//
// 只在**哈希相符**时调用：哈希相符说明事件流一致，此时统计也必须一致。
// 容差是刻意分字段的：
//
//   - kills / leaked / hp_left / reactions：引擎计数器，精确相等。哈希相符的
//     同一局不可能算出不同的击杀、漏怪、剩余血量或反应次数；reactions 同时
//     进入 loot 与任务进度，多报就是凭空多拿奖励。
//   - result：比的是引擎终态（`Win == PhaseWon`），不是客户端自称。Leaked 记的
//     是漏怪事件数，远程敌人重复攻击能让 kills+leaked 提前达到总怪数，而场上
//     仍有敌人；不比对 result 就能把引擎判负的局报成通关。
//   - score：允许 5% + 100 的余量。分数规则两端同源
//     （s.gameConfig(ctx).ScoreRules，/config 与重算都用它），
//     但发布窗口内客户端可能还缓存着旧 config，留一点余量避免误拒。
//     余量只容忍噪声：核验分更低时由 clampSettleToVerifiedScore 按核验分
//     重算星级与掉落，不允许多拿星（t269/F1）。
//   - duration_ms：客户端是墙钟，引擎是 50ms tick 的逻辑时钟。
//     卡顿/切后台只会让墙钟更**大**，所以只查上限（2 倍 + 30s）：
//     少报时长只会降低分数额度，没有作弊收益。
//   - waves：**刻意不比**。ReplayStats.Waves 只是「走到第几波」的展示值
//     （落 battles.wave_reached，作战报详情与运营统计），不参与星级、掉落、
//     胜利判定或任务进度；ValidateSettle 已把它限制在 [0, gl.WaveCount]。
//     引擎侧是 e.WaveIndex+1，与客户端口径差一波就整局误拒，收益为零。
//     测试 TestReplayStatsMismatchesIgnoresWaves 钉住这个省略。
func replayStatsMismatches(in domain.SettleInput, st domain.ReplayStats) []string {
	var out []string
	if (in.Result == "win") != st.Win {
		out = append(out, "result")
	}
	if int64(in.Kills) != st.Kills {
		out = append(out, "kills")
	}
	if int64(in.Leaked) != st.Leaked {
		out = append(out, "leaked")
	}
	if int64(in.HPLeft) != st.HPLeft {
		out = append(out, "hp_left")
	}
	if int64(in.Reactions) != st.Reactions {
		out = append(out, "reactions")
	}
	if in.Score > st.Score+scoreSlack(st.Score) {
		out = append(out, "score")
	}
	if int64(in.DurationMs) > st.DurationMs*2+durationSlackMs {
		out = append(out, "duration_ms")
	}
	return out
}

// durationSlackMs 是墙钟与逻辑时钟之间允许的固定余量。
const durationSlackMs = 30_000

// scoreSlack 返回分数比对允许的绝对余量（5% 与 100 取大）。
func scoreSlack(computed int64) int64 {
	slack := computed / 20
	if slack < 100 {
		slack = 100
	}
	return slack
}

// RecomputeEngineCounters 是重算各分支的累计计数。
//
// # 为什么不直接查台账
//
// 台账 `settle_recomputes` **只记不符**（部分索引
// `WHERE mismatched_fields <> '{}'` 就是明证）。于是：
//
//	「校验正常工作，100% 通过」-> 台账 0 行
//	「校验根本没跑」          -> 台账 0 行
//
// **两者在运营眼里完全一样**，而后者是灾难性的静默失败。
// 本仓已经吃过一次这样的亏（CI 里 vue-tsc 报 "Search string not found"
// 然后退出 0，类型检查一直是假绿）。
//
// 所以必须有「跑到了多少局」这个独立读数：
//
//	Verified  > 0        校验确实在跑
//	Verified == 0 且有结算  校验是死的 —— 这是必须告警的状态
type RecomputeEngineCounters struct {
	// Verified 是「重算跑完且一致」的局数。
	Verified int64 `json:"verified"`
	// Mismatch 是「重算跑完但不一致」的局数（不论是否拒发）。
	Mismatch int64 `json:"mismatch"`
	// CannotRun 是「重算没跑起来」的局数（缺输入 / 数据不完整）。
	// ⚠️ 它高不是好事也不是坏事，但**必须可见** ——
	//   它持续上涨意味着重算长期失效，而台账上看不出来。
	CannotRun int64 `json:"cannot_run"`
	// Skipped 是「客户端没上报 replay_hash」的局数（老客户端）。
	Skipped int64 `json:"skipped"`
}

// EngineCounters 读当前的重算计数快照。
func (s *Service) EngineCounters() RecomputeEngineCounters {
	return RecomputeEngineCounters{
		Verified:  atomic.LoadInt64(&s.recomputeVerified),
		Mismatch:  atomic.LoadInt64(&s.recomputeMismatch),
		CannotRun: atomic.LoadInt64(&s.recomputeCannotRun),
		Skipped:   atomic.LoadInt64(&s.recomputeSkipped),
	}
}

// resetEngineCounters 归零。**只给测试用。**
func (s *Service) resetEngineCounters() {
	atomic.StoreInt64(&s.recomputeVerified, 0)
	atomic.StoreInt64(&s.recomputeMismatch, 0)
	atomic.StoreInt64(&s.recomputeCannotRun, 0)
	atomic.StoreInt64(&s.recomputeSkipped, 0)
}
