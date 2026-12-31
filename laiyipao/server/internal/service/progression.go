// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"sort"
	"strconv"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/laiyipao/server/internal/domain"
)

// LoadMeProfile 是 /me 的编排（第 7 轮）：构筑快照（含 max_stage 与
// 评分点数，一趟 user_progress 查询）+ 纯函数评分一次取齐。
// HTTP 层只需拿结果，不再自己编排三段查询。
//
// 第 142 轮语义保持：max_stage 是「玩家进度」的服务端权威来源，
// 客户端 refreshProfile 恢复真实解锁进度。
func (s *Service) LoadMeProfile(ctx context.Context, userID int64) (map[string]any, domain.BuildRating, int, error) {
	build, parts, err := s.loadBuildSnapshotFull(ctx, userID)
	if err != nil {
		return nil, domain.BuildRating{}, 0, err
	}
	return build, computeRating(build, parts.masteryPoints), parts.maxStage, nil
}

// ComputePowerFor 是给运营接口用的包装。
//
// ⚠️ 第 103 轮移除了 `userID` —— 第 102 轮把 `computePower` 变成纯函数之后，
// 它就成了纯装饰。而 `ComputeRatingFor`（**同名的兄弟**）**确实**要查
// `user_progress`，仍然需要 userID —— 于是两个签名一度一模一样。
//
// 由 `TestNoFunctionIgnoresAParameter` 抓到：**级联**发现，
// 因为第 102 轮那条守卫只盯 `ctx`。
func (s *Service) ComputePowerFor(build map[string]any) int64 {
	return computePower(build)
}

// --- 专精点（I-3） ---

// LoadMastery 返回玩家专精点状态。
// 第 18 轮：两条串行查询（节点 + 点数）合并为**一条**（两个标量子查询，
// 一次往返）；专精页每次打开少一次 RTT，错误语义不变（fail-loud）。
func (s *Service) LoadMastery(ctx context.Context, userID int64) (int, []int, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT COALESCE((SELECT mastery_points FROM user_progress WHERE user_id = $1), 0),
		       COALESCE((SELECT array_agg(node_id ORDER BY node_id)
		                   FROM user_mastery_nodes WHERE user_id = $1), '{}')`,
		userID)
	if err != nil {
		return 0, nil, fmt.Errorf("load mastery: %w", err)
	}
	defer rows.Close()
	var points int
	var ids []int
	if !rows.Next() {
		return 0, nil, rows.Err()
	}
	if err := rows.Scan(&points, &ids); err != nil {
		return 0, nil, fmt.Errorf("scan mastery: %w", err)
	}
	if err := rows.Err(); err != nil {
		return 0, nil, err
	}
	// 非 nil 空切片：没有已点亮节点时返回 []（JSON 形状与旧实现一致）。
	if ids == nil {
		ids = []int{}
	}
	return points, ids, nil
}

// AllocateMastery 分配一个专精点。
//
// 校验全部交给 domain.EvaluateMastery —— HTTP 层不做"点一下就写入"，
// 避免前端绕过每层 2 个的限制。
func (s *Service) AllocateMastery(ctx context.Context, userID int64, nodeID int) error {
	return s.DB.Tx(ctx, func(tx txType) error {
		var points int
		if err := tx.QueryRow(ctx,
			`SELECT mastery_points FROM user_progress WHERE user_id = $1 FOR UPDATE`, userID).
			Scan(&points); err != nil {
			return fmt.Errorf("lock progress: %w", err)
		}

		selected, err := s.masterySelected(ctx, tx, userID)
		if err != nil {
			return err
		}
		if selected[nodeID] {
			return fmt.Errorf("%w: 该节点已点亮（取消请走重置）", ErrForbidden)
		}
		next := map[int]bool{}
		for k, v := range selected {
			next[k] = v
		}
		next[nodeID] = true

		if _, err := domain.EvaluateMastery(allMasteryNodes(), next, points); err != nil {
			return fmt.Errorf("%w: %s", ErrBadInput, err.Error())
		}
		if _, err := tx.Exec(ctx,
			`INSERT INTO user_mastery_nodes (user_id, node_id) VALUES ($1,$2)
			 ON CONFLICT (user_id, node_id) DO NOTHING`, userID, nodeID); err != nil {
			return fmt.Errorf("insert mastery node: %w", err)
		}
		return nil
	})
}

// ResetMastery 消耗一件 `mastery_reset` 道具，清空该玩家全部已点亮专精节点（重铸）。
//
// ## 产品语义（本轮落地的决策，README 已知边界第 16 条原「未做」项）
//
// `AllocateMastery` 是**只插不删**——选定方向后没有任何途径改向。
// `mastery_reset` 是唯一的「重铸」入口：花一件道具清空全部
// `user_mastery_nodes`，玩家得以重新分配。
//
// 专精**点数预算不变**（`user_progress.mastery_points` 由 `level_exp`
// 派生，清节点不影响已挣点数）；清空后 `0 个选中 ≤ 点数` 恒成立，
// 后续 `AllocateMastery` 的 `EvaluateMastery` 校验自然通过。
//
// ## 事务顺序：先锁节点判空、再扣道具、最后清节点
//
//   - 「道具不足」时不得清节点，否则等于白送一次重铸：必须先扣（不足即整批回滚，节点不动），再清。
//   - 「没有节点可清」时不得扣道具（t44）：网络重发、双端旧态、并发重提时，
//     spendToken 的条件 UPDATE 只防透支余额，不防把已经清空的状态再扣一件付费券。
//     所以扣券前先 FOR UPDATE 锁住该玩家的节点行并计数：并发重置会在行锁上排队，
//     后到者在 READ COMMITTED 下重读已删除的行得到 0 → ErrBadInput，余额/流水/审计都不动。
//
// 返回值是**清掉的节点数**（供审计与回执），不是「还剩多少」。
func (s *Service) ResetMastery(ctx context.Context, userID int64) (int, error) {
	var cleared int
	err := s.DB.Tx(ctx, func(tx txType) error {
		var locked int
		if err := tx.QueryRow(ctx,
			`SELECT COUNT(*) FROM (SELECT node_id FROM user_mastery_nodes WHERE user_id = $1 FOR UPDATE) locked_nodes`,
			userID).Scan(&locked); err != nil {
			return fmt.Errorf("lock mastery nodes: %w", err)
		}
		if locked == 0 {
			return fmt.Errorf("%w: 当前没有已点亮的专精节点，无需重铸", ErrBadInput)
		}
		if err := spendToken(ctx, tx, userID, "mastery_reset", "mastery_reset_used", userID); err != nil {
			return err
		}
		tag, err := tx.Exec(ctx, `DELETE FROM user_mastery_nodes WHERE user_id = $1`, userID)
		if err != nil {
			return fmt.Errorf("clear mastery nodes: %w", err)
		}
		cleared = int(tag.RowsAffected())
		// 清空 extra_slot 节点后专精额外槽位归零，裁掉超出基础预算的技能槽；
		// 否则重铸后玩家仍占着 6+ 个槽位，开战时 checkSlotBudget 直接拒绝。
		trimTag, err := tx.Exec(ctx,
			`DELETE FROM user_skill_slots WHERE user_id = $1 AND slot >= $2`, userID, domain.BaseSkillSlots)
		if err != nil {
			return fmt.Errorf("trim skill slots: %w", err)
		}
		trimmedSlots := int(trimTag.RowsAffected())
		// 审计：与 SaveLoadout 同一模式（admin_id=NULL，detail 是 JSONB）。
		if _, err := tx.Exec(ctx,
			`INSERT INTO admin_audit_logs (admin_id, username, action, target, detail)
			 VALUES (NULL, $1, $2, $3, $4)`,
			fmt.Sprintf("user#%d", userID), "mastery_reset",
			fmt.Sprintf("user#%d", userID), fmt.Sprintf("{\"cleared\":%d,\"trimmed_slots\":%d}", cleared, trimmedSlots)); err != nil {
			return fmt.Errorf("audit log: %w", err)
		}
		return nil
	})
	if err != nil {
		return 0, err
	}
	return cleared, nil
}

// lockChallengeStateOrdered 按**固定顺序**锁住一次挑战会触碰的全部跨用户行（第 79 轮）。
//
// # 缺陷：两个对向挑战必然死锁（有两处，不是一处）
//
// `ChallengeDefense` 会碰到**两个人的**三类行：
//
//  1. `user_daily_challenges`（挑战次数 / 被偷次数）
//     挑战者一行、被挑战者一行
//  2. `user_wallets`（窃取与发放）
//     被挑战者一行、挑战者一行
//  3. `defenses`（wins / losses）—— **只有被挑战者那一条**，无冲突
//
// 修复前的实际顺序是：
//
//	dailyChallengeCounters(挑战者)   ← 第 583 行，INSERT…ON CONFLICT DO UPDATE 会**拿行锁**
//	dailyChallengeCounters(被挑战者) ← 第 592 行
//	grantWallet(被挑战者, -take)     ← 第 702 行
//	grantWallet(挑战者, +stolen)     ← 第 726 行
//
// 也就是「挑战者→被挑战者」与「被挑战者→挑战者」**同时存在**。
// A 打 B 与 B 打 A 同时发生时：
//
//	Tx1  锁 counters[A] → counters[B] → wallets[B] → 等 wallets[A]
//	Tx2  锁 counters[B] → 等 counters[A]        → ...
//
// → PG `40P01 deadlock_detected` → failErr → **500**。
//
// 这是**自伤型 500**：两个玩家各点了一次挑战，服务端回 500，
// 而任何人看日志都得不出「是自己这边的问题」。
//
// 我第一版只修了钱包顺序（加 `ORDER BY user_id FOR UPDATE`），
// 实测**仍然死锁** 12 次里的 6 次 —— 因为计数器行在更早就被锁了。
// **只修一处并发原语，剩下那处会立刻把问题重新暴露出来。**
//
// # 修法：表分轮 + id 升序
//
//	第一轮：对**每个** id 升序 ensure+lock `user_daily_challenges`
//	第二轮：对**每个** id 升序 lock `user_wallets`
//
// 关键是**表顺序也必须固定**。若按「每个用户先 counters 再 wallets」，
// Tx1 是 `counters[A] wallets[A] counters[B] wallets[B]`，
// Tx2 是 `counters[B] wallets[B] counters[A] wallets[A]` —— 仍然互等。
// 分轮之后两个事务的加锁序列**逐字相同**，不可能互等。
//
// # 为什么不能用 pg_advisory_xact_lock
//
// advisory lock 与这两张表的行锁**不是同一把锁** ——
// 后续的 `INSERT … ON CONFLICT DO UPDATE` 与 `UPDATE user_wallets`
// 仍然按任意顺序拿行锁，死锁依旧。必须让**同一把**（行锁）有序获取。
//
// # 为什么 ensure 用 `ON CONFLICT DO UPDATE` 而不是 `DO NOTHING`
//
// `DO NOTHING` 对**已存在**的行不加锁 —— 那样预锁就漏掉了它们。
// `DO UPDATE SET challenge_date = $2`（$2 是同一个日期字面量）是个无操作更新
// （值没变），但它**确实**拿行锁。
// 「无操作更新」这个手法要写清楚，否则后来的人会以为是脏写法。
func lockChallengeStateOrdered(ctx context.Context, tx txType, userIDs []int64) error {
	// ⚠️ 第 98 轮：`challenge_date` 由 **Go** 决定，与每日任务 / 签到 / 商城同一个口径。
	//
	// 原来五处都用 `CURRENT_DATE`，由 **PG 会话时区**折算。
	// 防线挑战内部因此自洽，但它与**每日任务**的日界不同 —— 而两者
	// 语义上必须对齐：「今日通关 3 关」这个任务与「今日挑战次数上限」
	// 说的是同一个「今日」。
	//
	// 两者不同时刻翻页时（Go 本地 ≠ PG 会话时区，容器里 `time.Local` 常为 UTC）：
	// 玩家在凌晨到早上做的通关，任务在 08:00 就重置了，
	// 而挑战次数要等到北京 00:00 才重置 —— 于是「今日」有两个定义。
	//
	// 传**日期字面量**（与第 89 轮签到、第 97 轮商城同一手法）。
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")
	ids := dedupPositive(userIDs)
	if len(ids) == 0 {
		return nil
	}
	sort.Slice(ids, func(i, j int) bool { return ids[i] < ids[j] })

	// 第一轮：挑战计数器（**必须**先于钱包，全局固定）
	for _, id := range ids {
		// 无操作更新只为拿行锁 —— 见函数头的说明。
		if _, err := tx.Exec(ctx, `
			INSERT INTO user_daily_challenges (user_id, challenge_date, attempts, stolen_times)
			VALUES ($1, $2, 0, 0)
			ON CONFLICT (user_id, challenge_date)
			DO UPDATE SET challenge_date = $2`, id, today); err != nil {
			return fmt.Errorf("lock challenge counters of %d: %w", id, err)
		}
	}

	// 第二轮：钱包
	if _, err := tx.Exec(ctx, `
		SELECT user_id FROM user_wallets
		 WHERE user_id = ANY($1) ORDER BY user_id FOR UPDATE`, ids); err != nil {
		return fmt.Errorf("lock wallets: %w", err)
	}
	return nil
}

// dedupPositive 去重并丢弃非正 id。
//
// 去重的理由不是正确性（`ANY($1)` 命中重复无害）而是可观测性：
// 「锁了几行」这件事在日志/错误信息里要说得清。
func dedupPositive(ids []int64) []int64 {
	seen := make(map[int64]bool, len(ids))
	out := make([]int64, 0, len(ids))
	for _, id := range ids {
		if id <= 0 || seen[id] {
			continue
		}
		seen[id] = true
		out = append(out, id)
	}
	return out
}

func (s *Service) masterySelected(ctx context.Context, tx txType, userID int64) (map[int]bool, error) {
	rows, err := tx.Query(ctx,
		`SELECT node_id FROM user_mastery_nodes WHERE user_id = $1`, userID)
	if err != nil {
		return nil, fmt.Errorf("load selected: %w", err)
	}
	defer rows.Close()
	out := map[int]bool{}
	for rows.Next() {
		var id int
		if err := rows.Scan(&id); err != nil {
			return nil, err
		}
		out[id] = true
	}
	return out, rows.Err()
}

// --- 诊断（L-1） ---

// Diagnose 分析玩家在某关的卡点。
func (s *Service) Diagnose(ctx context.Context, userID int64, levelID, failedTimes int) (domain.Diagnose, error) {
	if levelID < 1 || levelID > domain.TotalLevels {
		return domain.Diagnose{}, fmt.Errorf("%w: 关卡 %d 不存在", ErrBadInput, levelID)
	}
	// 2026-10-21 (P2-7): the consecutive-failure count is computed **here**.
	//
	// It used to come from the client (`?failed_times=`), and the client
	// hardcoded it to 2 -- so every player saw the "stuck" diagnosis card on
	// their first attempt. The server already knows the real count
	// (battle_records records every result); letting the client guess is
	// letting it make things up.
	realFailed, err := s.countConsecutiveLosses(ctx, userID, levelID)
	if err != nil {
		return domain.Diagnose{}, err
	}
	// The client-provided value may only be **one ahead** of what we
	// computed: that is the battle that is currently in flight (it has
	// not been written to `battle_records` yet), so our record is one
	// behind the moment.
	//
	// ⚠️ 2026-10-21（二轮审计 P2）：此前是「客户端报多少就认多少」——
	// 客户端传 `failed_times=999999` 就能把计数抬到任意大，
	// 于是服务端的**权威计数被客户端的猜测推翻**，
	// 第一次挑战就能拿到「卡关诊断」卡。
	// 那正是 P2-7 要消灭的东西（「让客户端自己报」= 让它自己编）。
	//
	// 现在只允许「比我们多 1」（在途的那一局）。
	if failedTimes > realFailed+1 {
		failedTimes = realFailed + 1
	}
	if failedTimes > realFailed {
		realFailed = failedTimes
	}
	failedTimes = realFailed

	// R663：诊断要对着玩家真正打的那份关卡说（levels 表），
	// 否则运营改表后推进百分比会算错，把正常进度说成卡关。
	// 读库失败时退回生成器：诊断是排障面，不该因单关坏数据整体失败。
	gl, glErr := s.PlayerLevel(ctx, levelID)
	if glErr != nil {
		gl = domain.CachedLevel(levelID)
	}

	// 取最近若干局该关的战报做样本
	rows, err := s.pool.Query(ctx,
		`SELECT kills, elements_used FROM battle_records
		 WHERE user_id = $1 AND level_id = $2 ORDER BY created_at DESC LIMIT 10`, userID, levelID)
	if err != nil {
		return domain.Diagnose{}, fmt.Errorf("load recent battles: %w", err)
	}
	defer rows.Close()

	in := domain.DiagnoseInput{
		LevelID: levelID, FailedTimes: failedTimes,
		TotalEnemies: gl.TotalEnemies(),
		ElementsUsed: map[string]int{},
	}
	killsSum := 0
	samples := 0
	for rows.Next() {
		var kills int
		var elemRaw []byte
		if err := rows.Scan(&kills, &elemRaw); err != nil {
			return domain.Diagnose{}, err
		}
		elems := map[string]int{}
		// 第 149 轮：fail-loud。elements_used 坏掉（合法 jsonb 但非对象）时，
		// `_ =` 会静默把该样本的元素用量算成 0，诊断建议悄悄失真。改报错。
		if err := json.Unmarshal(elemRaw, &elems); err != nil {
			return domain.Diagnose{}, fmt.Errorf("diagnose: 战报元素用量非法 jsonb: %w", err)
		}
		for k, v := range elems {
			in.ElementsUsed[k] += v
		}
		killsSum += kills
		samples++
	}
	if err := rows.Err(); err != nil {
		return domain.Diagnose{}, err
	}
	if samples > 0 {
		in.Kills = killsSum / samples
	}

	// 取玩家当前技能携带的元素
	_, elements, err := s.loadSkillsAndSlots(ctx, int64(userID))
	if err != nil {
		return domain.Diagnose{}, err
	}
	for _, e := range elements {
		in.Loadout = append(in.Loadout, domain.Element(e))
	}
	sort.Slice(in.Loadout, func(i, j int) bool { return in.Loadout[i] < in.Loadout[j] })

	d := domain.DiagnoseFailure(in, gl)
	d.FailedTimes = failedTimes
	d.Stuck = failedTimes >= domain.StuckThreshold
	return d, nil
}

// countConsecutiveLosses counts how many losses in a row, starting from the
// most recent battle on that level.
//
// Semantics: walk back from the newest record on that level and count
// consecutive `result='lose'` rows. A `win` stops the walk -- winning means
// the level is beatable, so the failures before it were trial and error, not
// being stuck.
//
// Never played the level -> 0 (never failed).
func (s *Service) countConsecutiveLosses(ctx context.Context, userID int64, levelID int) (int, error) {
	// ⚠️ LIMIT 20 会把计数**封顶在 20**（连输 50 次也只数到 20）。
	//
	// 这**不影响**判定：`FailedTimes` 只作阈值用
	// （`domain.StuckThreshold = 2`、`reactionsLow := ... >= 2`），
	// 20 和 50 落在同一个区间。而且这个数字**不显示**给玩家。
	//
	// 之所以写在这里：2026-10-21 的二轮审计把它标成了 P2，
	// 复核后确认**无害** —— 记下来是为了下一次审计不要再重复报一遍。
	rows, err := s.pool.Query(ctx,
		`SELECT result FROM battle_records
		 WHERE user_id = $1 AND level_id = $2
		 ORDER BY created_at DESC, id DESC LIMIT 20`, userID, levelID)
	if err != nil {
		return 0, fmt.Errorf("count consecutive losses: %w", err)
	}
	defer rows.Close()
	n := 0
	for rows.Next() {
		var result string
		if err := rows.Scan(&result); err != nil {
			return 0, err
		}
		if result != "lose" {
			break
		}
		n++
	}
	if err := rows.Err(); err != nil {
		return 0, err
	}
	return n, nil
}

// --- 防线（I-5） ---

// DefenseView 是防线展示对象。
type DefenseView struct {
	ID               int64          `json:"id"`
	OwnerID          int64          `json:"owner_id"`
	OwnerName        string         `json:"owner_name"`
	Name             string         `json:"name"`
	Power            int64          `json:"power"`
	ElementCoverage  int            `json:"element_coverage"`
	MasteryDone      int            `json:"mastery_done"`
	Wins             int            `json:"wins"`
	Losses           int            `json:"losses"`
	ShieldedUntil    *time.Time     `json:"shielded_until,omitempty"`
	Snapshot         map[string]any `json:"snapshot,omitempty"`
	SnapshotHash     string         `json:"snapshot_hash,omitempty"`
	ChallengedToday  int            `json:"challenged_today"`
	MyAttemptsToday  int            `json:"my_attempts_today"`
	MyStolenToday    int            `json:"my_stolen_today"`
	AttemptLimit     int            `json:"attempt_limit"`
	CanChallenge     bool           `json:"can_challenge"`
	ChallengeBlocked string         `json:"challenge_blocked,omitempty"`
}

// DefenseAttemptLimit 每日挑战次数上限。
const DefenseAttemptLimit = 3

// DefenseStolenLimit 每日被偷次数上限。
const DefenseStolenLimit = 2

// ListDefenses 返回候选防线（不含自己）与自己的防线。
func (s *Service) ListDefenses(ctx context.Context, userID int64) (mine *DefenseView, candidates []DefenseView, err error) {
	attempts, stolen, err := s.dailyChallengeCounters(ctx, userID)
	if err != nil {
		return nil, nil, err
	}

	rows, err := s.pool.Query(ctx, `
		SELECT d.id, d.owner_id, u.nickname, d.name, d.power, d.element_coverage, d.mastery_done,
		       d.wins, d.losses, d.shielded_until, d.snapshot, d.snapshot_hash
		FROM defenses d JOIN users u ON u.id = d.owner_id
		WHERE d.owner_id <> $1 AND u.status = 1
		ORDER BY d.power DESC LIMIT 20`, userID)
	if err != nil {
		return nil, nil, fmt.Errorf("list defenses: %w", err)
	}
	defer rows.Close()
	for rows.Next() {
		var v DefenseView
		if err := rows.Scan(&v.ID, &v.OwnerID, &v.OwnerName, &v.Name, &v.Power,
			&v.ElementCoverage, &v.MasteryDone, &v.Wins, &v.Losses, &v.ShieldedUntil,
			&v.Snapshot, &v.SnapshotHash); err != nil {
			return nil, nil, err
		}
		v.CanChallenge = attempts < DefenseAttemptLimit
		if v.CanChallenge {
			v.ChallengeBlocked = ""
		} else {
			v.ChallengeBlocked = fmt.Sprintf("今日挑战次数已用尽（%d/%d）", attempts, DefenseAttemptLimit)
		}
		if v.ShieldedUntil != nil && v.ShieldedUntil.After(time.Now()) {
			// 护盾期内不可挑战，必须同时关掉 can_challenge，
			// 否则客户端只看 can_challenge 就会放行，服务端再拒绝 —— 体验割裂。
			v.CanChallenge = false
			v.ChallengeBlocked = "对方开启了 24 小时护盾"
		}
		candidates = append(candidates, v)
	}
	if err := rows.Err(); err != nil {
		return nil, nil, err
	}

	var own DefenseView
	// DefenseView 声明了 my_attempts_today / attempt_limit，且函数开头已经
	// 读到当日真实 attempts（候选的 can_challenge 就是据此算的）。必须回填，
	// 否则 GET /api/v1/defenses 的 mine 恒为 0，客户端「今日剩余 N 次」
	// 永远显示满额，玩家次数用尽后点挑战才被 403 拒绝。
	own.MyAttemptsToday = attempts
	// 同一个 dailyChallengeCounters 已经读到 stolen_times：防守方当天被偷了几次。
	// 不回填则 mine.my_stolen_today 恒为 0，防守方看不到自己当天的损失次数。
	own.MyStolenToday = stolen
	own.AttemptLimit = DefenseAttemptLimit
	err = s.pool.QueryRow(ctx, `
		SELECT d.id, d.owner_id, u.nickname, d.name, d.power, d.element_coverage, d.mastery_done,
		       d.wins, d.losses, d.shielded_until, d.snapshot, d.snapshot_hash
		FROM defenses d JOIN users u ON u.id = d.owner_id
		WHERE d.owner_id = $1`, userID).
		Scan(&own.ID, &own.OwnerID, &own.OwnerName, &own.Name, &own.Power,
			&own.ElementCoverage, &own.MasteryDone, &own.Wins, &own.Losses,
			&own.ShieldedUntil, &own.Snapshot, &own.SnapshotHash)
	switch {
	case err == nil:
		// snapshot 落库是 jsonb，Scan 进 map 后即已解码，无需再 Unmarshal
		mine = &own
	case errors.Is(err, pgx.ErrNoRows):
		// 还没保存过防线：mine 保持 nil，前端据此显示「尚未布置」。
	default:
		// ⚠️ 原实现是 `if err == nil { mine = &own }`——连接断、超时、权限失败		// 全都落进「没保存过防线」这一支，接口 200 + mine=null。
		// 「你没有防线」和「查不到防线」对玩家是两件事：前者要去布置，
		// 后者要去报障。这里必须 fail-loud。
		return nil, nil, fmt.Errorf("load own defense: %w", err)
	}
	return mine, candidates, nil
}

// dailyChallengeCounters 读当日挑战计数。
//
// ⚠️ 第 154 轮：**只读**。原实现是一条 `INSERT … ON CONFLICT DO UPDATE`：
//
//	INSERT INTO user_daily_challenges (user_id, challenge_date, attempts, stolen_times)
//	VALUES ($1, $2, 0, 0)
//	ON CONFLICT (user_id, challenge_date) DO UPDATE SET challenge_date = $2
//	RETURNING attempts, stolen_times
//
// 而它的调用方 `ListDefenses` 对应 **GET /api/v1/defenses** ——
// 一个纯读端点每次被浏览都在写库。后果有三条，都不需要恶意触发：
//
//  1. 每个看过防线列表的玩家每天都落一行，表随 DAU 单调增长；
//  2. DO UPDATE 会拿**行锁**，与 `ChallengeDefense` 的预锁竞争；
//  3. 一个 GET 请求放大成写放大路径 —— 客户端刷新一次就是一次写。
//
// `ChallengeDefense` 仍走 `dailyChallengeCountersTx` 在建行语义下
// 确保行存在（那里是 UPSERT，理由见函数头）。读路径改为行不存在即 0。
// DailyChallengeAttempts 返回玩家今日已用/剩余防线挑战次数（纯读，不写库）。
// 供 GET /api/v1/defenses 顶层展示，未布置防线的玩家也能看到真实额度。
func (s *Service) DailyChallengeAttempts(ctx context.Context, userID int64) (used, remaining int, err error) {
	attempts, _, err := s.dailyChallengeCounters(ctx, userID)
	if err != nil {
		return 0, 0, err
	}
	remaining = DefenseAttemptLimit - attempts
	if remaining < 0 {
		remaining = 0
	}
	return attempts, remaining, nil
}

func (s *Service) dailyChallengeCounters(ctx context.Context, userID int64) (attempts, stolen int, err error) {
	// ⚠️ 第 98 轮：`challenge_date` 由 **Go** 决定，与每日任务 / 签到 / 商城同一个口径。
	//
	// 原来五处都用 `CURRENT_DATE`，由 **PG 会话时区**折算。
	// 防线挑战内部因此自洽，但它与**每日任务**的日界不同 —— 而两者
	// 语义上必须对齐：「今日通关 3 关」这个任务与「今日挑战次数上限」
	// 说的是同一个「今日」。
	//
	// 两者不同时刻翻页时（Go 本地 ≠ PG 会话时区，容器里 `time.Local` 常为 UTC）：
	// 玩家在凌晨到早上做的通关，任务在 08:00 就重置了，
	// 而挑战次数要等到北京 00:00 才重置 —— 于是「今日」有两个定义。
	//
	// 传**日期字面量**（与第 89 轮签到、第 97 轮商城同一手法）。
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")
	err = s.pool.QueryRow(ctx,
		`SELECT attempts, stolen_times FROM user_daily_challenges
		 WHERE user_id = $1 AND challenge_date = $2`, userID, today).
		Scan(&attempts, &stolen)
	if errors.Is(err, pgx.ErrNoRows) {
		// 今天还没挑战过 —— 行不存在等价于两项都是 0。
		// 不能为了"读起来方便"在这里补一行，见函数头第 154 轮的说明。
		return 0, 0, nil
	}
	return attempts, stolen, err
}

// SaveDefenseInput 是保存防线的请求。
type SaveDefenseInput struct {
	Name         string `json:"name"`
	Skills       []int  `json:"skills"`
	Equipment    []int  `json:"equipment"`
	MasteryNodes []int  `json:"mastery_nodes"`
	// Works 是三件防御工事的编码（slow_belt / block_wall / tesla_grid）
	Works       []string `json:"works"`
	ShieldHours int      `json:"shield_hours"`
}

// SaveDefense 保存/更新玩家防线快照。
//
// 快照是"我的构筑"的固化：挑战者在客户端用这套构筑本地模拟，
// 服务端不跑战斗引擎（这是 I-5 能成立的关键）。
// validDefenseWorks 是允许的工程装置白名单。
//
// ⚠️ 必须白名单而不是黑名单：装置直接折算成攻方属性加成
// （见 miniapp/src/game/defense.ts 的 applyWorks），
// 传一个未知 code 进来虽然会被忽略，但传已知 code 的**非法组合**
// 就能凭空获得三份加成。
var validDefenseWorks = map[string]bool{
	"slow_belt":  true,
	"block_wall": true,
	"tesla_grid": true,
}

// validateDefenseOwnership 校验上报的构筑项确实属于该用户。
//
// ⚠️ 这是必需的，不是防御性编程：I-5 的设计是「挑战者用这份快照
// 在本地模拟」，所以快照内容直接决定别人挑战你的基准。
// 不校验的话玩家可以冻结一份从未拥有过的技能/装备/专精构成的防线，
// 让所有挑战者的模拟结果失去意义。
//
// 参照实现是 SaveLoadout（loadout.go），它对技能做了同样的校验。
//
// # 为什么是批量查询（2026-10-29）
//
// 原实现对每个 id 单独 `SELECT COUNT(*)`：技能 ≤12、装备 ≤18、专精节点可达
// 96，最坏一次保存要 **126 次往返**，全部发生在 HTTP 请求的同步路径上。
// 三类各压成一条 `= ANY($2)`，往返固定为 3 次。
//
// 报错**仍按入参顺序**取第一个缺失项——逐条版的用户可见错误是「第一个缺失的
// 那个 id」，批量版若按查询返回顺序报错会让同一个请求的错误信息随 PG 计划漂移。
func (s *Service) validateDefenseOwnership(ctx context.Context, userID int64, in SaveDefenseInput) error {
	if len(in.Skills) > 12 {
		return fmt.Errorf("%w: 技能数量 %d 过多", ErrBadInput, len(in.Skills))
	}
	if err := s.requireAllOwned(ctx, userID, "user_skills", "skill_id", in.Skills,
		"技能 %d 未解锁"); err != nil {
		return err
	}
	if err := s.requireAllOwned(ctx, userID, "user_equipment", "equipment_id", in.Equipment,
		"装备 %d 未拥有"); err != nil {
		return err
	}
	if err := s.requireAllOwned(ctx, userID, "user_mastery_nodes", "node_id", in.MasteryNodes,
		"专精节点 %d 未投入"); err != nil {
		return err
	}
	if len(in.Works) > 3 {
		return fmt.Errorf("%w: 工程装置最多 3 个", ErrBadInput)
	}
	for _, w := range in.Works {
		if !validDefenseWorks[w] {
			return fmt.Errorf("%w: 未知工程装置 %q", ErrBadInput, w)
		}
	}
	// 护盾时长必须收敛。传 9999999 等于永久护盾，
	// 而重开护盾既无冷却也无成本 —— 等于免费获得无限免偷。
	if in.ShieldHours < 0 || in.ShieldHours > MaxDefenseShieldHours {
		return fmt.Errorf("%w: 护盾时长须在 0..%d 小时", ErrBadInput, MaxDefenseShieldHours)
	}
	return nil
}

// requireAllOwned 用一条 `= ANY($2)` 校验 ids 全部归 userID 所有。
//
// table / column 是本文件内的编译期常量，不来自外部输入，故直接拼进 SQL
// （列名与表名无法参数化）；值始终走占位符。
func (s *Service) requireAllOwned(
	ctx context.Context, userID int64, table, column string, ids []int, missingFmt string,
) error {
	wanted := make([]int64, 0, len(ids))
	for _, id := range ids {
		if id <= 0 {
			continue
		}
		wanted = append(wanted, int64(id))
	}
	if len(wanted) == 0 {
		return nil
	}
	query := fmt.Sprintf(
		`SELECT %s FROM %s WHERE user_id = $1 AND %s = ANY($2)`, column, table, column)
	rows, err := s.pool.Query(ctx, query, userID, wanted)
	if err != nil {
		return err
	}
	defer rows.Close()

	owned := make(map[int64]struct{}, len(wanted))
	for rows.Next() {
		var id int64
		if err := rows.Scan(&id); err != nil {
			return err
		}
		owned[id] = struct{}{}
	}
	// 迭代中途断连必须报错：否则「查了一半」会被当成「这些都没拥有」，
	// 玩家看到的是「技能 7 未解锁」而不是数据库故障。
	if err := rows.Err(); err != nil {
		return err
	}
	for _, id := range wanted {
		if _, ok := owned[id]; !ok {
			return fmt.Errorf("%w: "+missingFmt, ErrBadInput, id)
		}
	}
	return nil
}

// MaxDefenseShieldHours 护盾时长上限（小时）。
const MaxDefenseShieldHours = 24

// MaxDefenseNameLen 防线名长度上限。
const MaxDefenseNameLen = 32

func (s *Service) SaveDefense(ctx context.Context, userID int64, in SaveDefenseInput) (DefenseView, error) {
	if in.Name == "" {
		in.Name = "我的防线"
	}
	if len([]rune(in.Name)) > MaxDefenseNameLen {
		return DefenseView{}, fmt.Errorf("%w: 防线名超过 %d 字", ErrBadInput, MaxDefenseNameLen)
	}
	if err := s.validateDefenseOwnership(ctx, userID, in); err != nil {
		return DefenseView{}, err
	}
	// 第 6 轮：快照与原始件一次取齐，评分点数从 parts 带入（不再二次查库）。
	build, parts, err := s.loadBuildSnapshotFull(ctx, userID)
	if err != nil {
		return DefenseView{}, err
	}
	elements := buildElements(build)
	mastery, _ := build["mastery_nodes"].([]int)
	rating := computeRating(build, parts.masteryPoints)
	power := computePower(build)

	snapshot := map[string]any{
		"skills":        in.Skills,
		"equipment":     in.Equipment,
		"mastery_nodes": in.MasteryNodes,
		"works":         in.Works,
		"elements":      elements,
		"mastery":       mastery,
		"rating":        rating,
	}
	snapshotRaw, err := json.Marshal(snapshot)
	if err != nil {
		return DefenseView{}, err
	}
	hash := domain.SnapshotHash(snapshotRaw)

	var shielded *time.Time
	if in.ShieldHours > 0 {
		t := time.Now().Add(time.Duration(in.ShieldHours) * time.Hour)
		shielded = &t
	}

	// ⚠️ upsert / DELETE / INSERT 三条语句必须在**同一事务**内。
	// 之前逐条用 s.pool 执行：并发两次保存会交错成
	// A DELETE → B DELETE → A INSERT slot0 → B INSERT slot0，
	// 第二个撞上 idx_defense_works_slot 唯一索引 → 500，
	// 且 defense_works 停留在部分写入状态（工事数少于快照里的）。
	// 中途崩溃同样会让 works 被清空而 snapshot 已更新，两者永久不一致。
	var id int64
	// ⚠️ R133（时间字段写后必读）：`shielded_until` 是这条写路径唯一的时刻字段，
	// 入参是 Go 的 time.Time（纳秒），落库只到微秒。改前响应里的 DefenseView
	// 根本不填这个字段（请求 shield_hours=24，响应却没有 shielded_until），
	// 前端无法确认护盾是否生效。这里读回库值再回填。
	var storedShieldedUntil *time.Time
	var wins, losses int
	err = s.DB.Tx(ctx, func(tx txType) error {
		// 一个玩家一条防线，defenses.owner_id 建了唯一索引，用 upsert
		if err := tx.QueryRow(ctx, `
			INSERT INTO defenses (owner_id, name, power, element_coverage, mastery_done,
			                      snapshot, snapshot_hash, shielded_until)
			VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
			ON CONFLICT (owner_id) DO UPDATE SET
			  name = EXCLUDED.name, power = EXCLUDED.power,
			  element_coverage = EXCLUDED.element_coverage, mastery_done = EXCLUDED.mastery_done,
			  snapshot = EXCLUDED.snapshot, snapshot_hash = EXCLUDED.snapshot_hash,
			  shielded_until = EXCLUDED.shielded_until, updated_at = now()
			RETURNING id, wins, losses, shielded_until`,
			userID, in.Name, power, rating.ElementCoverage, rating.MasteryDone,
			snapshotRaw, hash, shielded).Scan(&id, &wins, &losses, &storedShieldedUntil); err != nil {
			return fmt.Errorf("save defense: %w", err)
		}

		// 同步工程装置
		if _, err := tx.Exec(ctx, `DELETE FROM defense_works WHERE user_id = $1`, userID); err != nil {
			return err
		}
		for i, code := range in.Works {
			if i >= 3 {
				break
			}
			if _, err := tx.Exec(ctx,
				`INSERT INTO defense_works (user_id, code, level, slot) VALUES ($1,$2,$3,$4)`,
				userID, code, 1, i); err != nil {
				return fmt.Errorf("save works: %w", err)
			}
		}
		return nil
	})
	if err != nil {
		return DefenseView{}, err
	}
	return DefenseView{
		ID: id, OwnerID: userID, Name: in.Name, Power: power,
		ElementCoverage: rating.ElementCoverage, MasteryDone: rating.MasteryDone,
		Wins:          wins, Losses: losses,
		ShieldedUntil: storedShieldedUntil,
		Snapshot:      snapshot, SnapshotHash: hash,
	}, nil
}

// DeleteMyDefense 删除玩家自己的防线（2026-10-31 实质优化第 32 轮）。
//
// 此前玩家布置防线后只能覆盖保存，无法清空 —— 不想被挑战时
// 没有任何办法让别人找不到自己。删除后：
//   - 其他玩家无法再挑战该防线；
//   - `defense_challenges` 随外键 CASCADE 删除（挑战历史里这条消失，
//     可接受，见 MyChallengeHistory 注释）。
//
// 不存在防线时返回 ErrNotFound（区别于「删除成功但什么都没发生」）。
func (s *Service) DeleteMyDefense(ctx context.Context, userID int64) error {
	ct, err := s.pool.Exec(ctx, `DELETE FROM defenses WHERE owner_id = $1`, userID)
	if err != nil {
		return fmt.Errorf("delete my defense: %w", err)
	}
	if ct.RowsAffected() == 0 {
		return fmt.Errorf("%w: 你还没有设置防线", ErrNotFound)
	}
	return nil
}

// ChallengeInput 是挑战请求。
type ChallengeInput struct {
	// ⚠️ 第 132 轮：seed 由 int64 改成**字符串**，与结算面（battle/economy/
	// verification）同口径 —— int64 超过 2^53 后 JSON number 在 JS 侧即失精，
	// 防线挑战的本地模拟引擎（defense.ts）用 63-bit bigint 生成种子，
	// 客户端必须按字符串上报，服务端解析回 int64 落库。
	Seed       string `json:"seed"`
	Won        bool   `json:"won"`
	DurationMs int    `json:"duration_ms"`
	HPLeftPct  int    `json:"hp_left_pct"`
	ReplayHash string `json:"replay_hash"`
	// ReplaySkills 是挑战者构筑的 S 段（2026-10-20，DECISIONS D4）。
	//
	// 与结算面的 `SettleInput.ReplaySkills` 同格式、同口径：
	// `slot:skillId:baseDamage:applyStacks:heatCost` 按字符串升序逗号连接。
	// 服务端按挑战者的 `user_skill_slots` 重算并**逐字比对** ——
	// 它抓得住「谎报一套不同的构筑」（最常见的作弊面），
	// 仍抓不到「胜负本身」（服务端不跑引擎，I-5 取舍不变）。
	// 空串放行：老客户端不上报这个字段，直接拒会把它们全部锁死。
	ReplaySkills string `json:"replay_skills"`
}

// challengeSeedValue 解析并校验挑战 seed（字符串形态）。
//
// 引擎侧（defense.ts）对种子做 63-bit 掩码 `& (2^63-1)`，
// 合法范围 [0, 2^63-1]。ParseInt(_,10,64) 对越界（> MaxInt64）与非数字都报错，
// 负数另拒。任何非法值 → ErrInvalidField（422），不落到库里。
func challengeSeedValue(s string) (int64, error) {
	if s == "" {
		return 0, fmt.Errorf("%w：seed 不能为空", domain.ErrInvalidField)
	}
	v, err := strconv.ParseInt(s, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("%w：seed 必须是 ≤2^63-1 的十进制整数，收到 %q", domain.ErrInvalidField, s)
	}
	if v < 0 {
		return 0, fmt.Errorf("%w：seed 必须非负，收到 %q", domain.ErrInvalidField, s)
	}
	return v, nil
}

// 挑战上报字段的边界（第 69 轮）。
//
// # 缺陷：三个字段零校验，而目标列都是 INTEGER / TEXT
//
// `ChallengeInput` 的 `DurationMs` / `HPLeftPct` / `ReplayHash` 此前
// **一个都没有校验**，而 `defense_challenges` 的对应列是：
//
//	duration_ms  INTEGER
//	hp_left_pct  INTEGER  -- 挑战者剩余血量百分比
//	replay_hash  TEXT
//
// 于是上报 `duration_ms: 2147483648` 或 `hp_left_pct: 2147483648` 时：
//
//	PG ERROR 22003 integer out of range -> failErr -> **500**
//
// 任何玩家都能定向让任意目标的挑战接口持续 500。
//
// # 与结算面的对比
//
// `SettleInput` 那一侧第 62/63 轮刚补过边界（集合字段溢出、duration_ms 上界）。
// 这里是同一族的**另一个入口** —— 反射式覆盖率守卫 `settle_coverage_test.go`
// 只管 `SettleInput`，所以防线挑战这条路径一直没人看。
//
// 这正是「守卫覆盖了一个结构、漏了同族的另一个」。
const (
	// MaxChallengeDurationMs 与结算面的 MaxPlausibleDurationMs 同量级（24h）。
	MaxChallengeDurationMs = 24 * 60 * 60 * 1000
	// MaxChallengeReplayHashLen 与结算面的 maxReplayHashLen 同值。
	//
	// 引擎产出的是 `hex16(fnv1a64(...))` = 16 个十六进制字符，
	// 取 64 是给「将来换哈希算法」留余量，同时拒绝「传一段文章」。
	MaxChallengeReplayHashLen = 64
)

// ValidateChallengeInput 校验挑战上报的字段边界。
func ValidateChallengeInput(in ChallengeInput) error {
	// 种子（第 132 轮）：字符串形态，必须能解析成 [0, 2^63-1] 的整数。
	// 与结算面同口径 —— 客户端用 bigint 生成 63-bit 种子，必须按字符串上报，
	// 否则 >2^53 的种子在 JSON number 里失精、落库即错。
	if _, err := challengeSeedValue(in.Seed); err != nil {
		return err
	}
	// 时长：必须为正（与结算面同），且有上界。
	// 下界 0 意味着「这一局 0 毫秒就结束了」—— 那不是任何真实对局。
	if in.DurationMs <= 0 || in.DurationMs > MaxChallengeDurationMs {
		return fmt.Errorf("%w：挑战时长 %dms 必须在 (0, %d] 内",
			domain.ErrInvalidField, in.DurationMs, MaxChallengeDurationMs)
	}
	// 剩余血量百分比：语义上是 0..100 的整数。
	//
	// 上界不是「随便取个大的」—— hp_left_pct 是**百分比**，
	// 100 之外的值在分析与展示上都没有意义，
	// 而它会直接进运营看板上「挑战者剩余血量」那一列。
	if in.HPLeftPct < 0 || in.HPLeftPct > 100 {
		return fmt.Errorf("%w：剩余血量百分比 %d 必须在 [0, 100] 内",
			domain.ErrInvalidField, in.HPLeftPct)
	}
	// 回放哈希：长度上限与结算面一致。
	//
	// 同一处 TEXT 列若不限长，单次可写入接近 1MB ——
	// 而这个端点**没有归属校验**（见 README 已知边界的第 3 条），
	// 任意注册用户都能对任意 defense_id 写入。
	if len(in.ReplayHash) > MaxChallengeReplayHashLen {
		return fmt.Errorf("%w：replay_hash 长 %d 字符，上限 %d",
			domain.ErrInvalidField, len(in.ReplayHash), MaxChallengeReplayHashLen)
	}
	// 构筑 S 段（D4，2026-10-20）：长度上限与结算面**同一个常量**，
	// 不在这里再写一个 1024 —— 同一个量两份常量，漂了不报错（约束 4）。
	if len(in.ReplaySkills) > domain.ReplaySkillsMaxLen {
		return fmt.Errorf("%w：replay_skills 长 %d 字符，上限 %d",
			domain.ErrInvalidField, len(in.ReplaySkills), domain.ReplaySkillsMaxLen)
	}
	return nil
}

// ChallengeResult 是挑战结算。
type ChallengeResult struct {
	Won              bool             `json:"won"`
	Stolen           map[string]int64 `json:"stolen"`
	Owner            string           `json:"owner_name"`
	Power            int64            `json:"owner_power"`
	MyAttempts       int              `json:"my_attempts_today"`
	OwnerStolenToday int              `json:"owner_stolen_today"`
}

// ChallengeDefense 挑战他人防线。
//
// 防刷的三道闸：
//  1. 每日挑战次数上限（3）
//  2. 对方每日被偷次数上限（2）与 24h 护盾
//  3. 窃取比例固定 10%，且受全局掉落封顶
func (s *Service) ChallengeDefense(ctx context.Context, userID, defenseID int64, in ChallengeInput) (ChallengeResult, error) {
	// ⚠️ 第 98 轮：`challenge_date` 由 **Go** 决定，与每日任务 / 签到 / 商城同一个口径。
	//
	// 原来五处都用 `CURRENT_DATE`，由 **PG 会话时区**折算。
	// 防线挑战内部因此自洽，但它与**每日任务**的日界不同 —— 而两者
	// 语义上必须对齐：「今日通关 3 关」这个任务与「今日挑战次数上限」
	// 说的是同一个「今日」。
	//
	// 两者不同时刻翻页时（Go 本地 ≠ PG 会话时区，容器里 `time.Local` 常为 UTC）：
	// 玩家在凌晨到早上做的通关，任务在 08:00 就重置了，
	// 而挑战次数要等到北京 00:00 才重置 —— 于是「今日」有两个定义。
	//
	// 传**日期字面量**（与第 89 轮签到、第 97 轮商城同一手法）。
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")
	// ⚠️ 第 69 轮：上报字段边界校验放在**事务之外**。
	//
	// 理由有两条，都不是风格问题：
	//  1. 它是**请求校验**而不是业务规则 —— 一个 duration_ms 越界的请求
	//     本来就不该开事务、开行锁。
	//  2. 放在事务内的话，PG 的 22003 会在事务中间炸出来，
	//     而它是个**真 500** —— 混进服务故障告警把真故障淹掉。
	//
	// 放在外面则它是一个可分类的 ErrInvalidField -> 422，
	// 客户端能看到「上报不可信」而不是「服务内部错误」。
	if err := ValidateChallengeInput(in); err != nil {
		return ChallengeResult{}, err
	}

	// 构筑 S 段校验（D4，2026-10-20）：抓「谎报构筑」。
	//
	// 与结算面同一套判据：空串放行（老客户端兼容），非空必须与服务端
	// 按 `user_skill_slots` 重算的 S 段**逐字相等**。
	// 它抓不住「胜负本身」—— 服务端仍不跑引擎（I-5 取舍不变），
	// 但把最常见的作弊面（谎报一套更强的构筑去挑战）堵上。
	// 台账/熔断不在这里做：挑战面不重算引擎，没有「不符率」可熔断。
	if in.ReplaySkills != "" {
		expect, err := s.replaySkillsSegment(ctx, userID)
		if err != nil {
			return ChallengeResult{}, fmt.Errorf("recompute replay skills: %w", err)
		}
		if in.ReplaySkills != expect {
			return ChallengeResult{}, fmt.Errorf(
				"%w：挑战上报的构筑与当前出战配置不符", ErrReplaySkillsMismatch)
		}
	}

	var res ChallengeResult
	err := s.DB.Tx(ctx, func(tx txType) error {
		var ownerID int64
		var ownerName string
		var power int64
		var shielded *time.Time
		if err := tx.QueryRow(ctx,
			`SELECT owner_id, name, power, shielded_until FROM defenses WHERE id = $1`,
			defenseID).Scan(&ownerID, &ownerName, &power, &shielded); err != nil {
			return fmt.Errorf("%w: defense %d", ErrNotFound, defenseID)
		}
		if ownerID == userID {
			return fmt.Errorf("%w: 不能挑战自己的防线", ErrForbidden)
		}
		if shielded != nil && shielded.After(time.Now()) {
			return fmt.Errorf("%w: 对方开启了护盾", ErrForbidden)
		}

		// ⚠️ 第 126 轮：预锁必须**先于计数器读取**。
		//
		// 第 79 轮修的是**钱包**锁序（下方窃取分支「对方→自己」互锁），
		// 但当时把预锁放在了 `dailyChallengeCountersTx` **之后** ——
		// 而计数器读取本身就会按「自己 → 对方」拿 `user_daily_challenges`
		// 的行锁，预锁到来时那两行**已经**按任意序锁住了。
		//
		// 于是残留一个死锁窗口：两个玩家**当日第一次**互打
		// （`user_daily_challenges` 里今天的行都还不存在）时：
		//
		//	Tx1（A 打 B）先锁 counters[A] → 等 counters[B]
		//	Tx2（B 打 A）先锁 counters[B] → 等 counters[A]
		//
		// `ON CONFLICT DO UPDATE` 会等对面**未提交**的 INSERT，
		// 完美成环 → PG 40P01 → 两个诚实玩家各点一次挑战、各收一个 500。
		//
		// 修：把预锁上移到计数器读取之前。两笔并发挑战的加锁序列
		// 从此全局一致（升序），计数器读取只会命中**已锁**行、不再引入
		// 新锁序。被拒路径（自用尽 / 护盾）仍在读前退出，语义不变。
		if err := lockChallengeStateOrdered(ctx, tx, []int64{userID, ownerID}); err != nil {
			return err
		}

		attempts, _, err := s.dailyChallengeCountersTx(ctx, tx, userID)
		if err != nil {
			return err
		}
		if attempts >= DefenseAttemptLimit {
			return fmt.Errorf("%w: 今日挑战次数已用尽（%d/%d）", ErrForbidden, attempts, DefenseAttemptLimit)
		}

		// 判定能否实际窃取
		_, ownerStolen, err := s.dailyChallengeCountersTx(ctx, tx, ownerID)
		if err != nil {
			return err
		}

		// ⚠️ 第 79 轮：**按 user_id 升序预锁**两个钱包行。
		//
		// # 缺陷：两个对向挑战必然死锁
		//
		// 下面两处会锁 `user_wallets` 的行：
		//
		//   608 行  grantWallet(ownerID, -take)   ← 先锁【对方】
		//   632 行  grantWallet(userID,  stolen)  ← 后锁【自己】
		//
		// 于是锁顺序是「对方 → 自己」。而两个玩家同时互打时：
		//
		//   Tx1（A 打 B 的防线）  锁 wallets[B] → 等 wallets[A]
		//   Tx2（B 打 A 的防线）  锁 wallets[A] → 等 wallets[B]
		//
		// 互等 → PG 报 `40P01 deadlock_detected` → failErr → **500**。
		//
		// 这是**自伤型 500**：两个玩家各点了一次挑战，服务端回 500，
		// 而任何人看日志都得不出「是自己这边的问题」。
		//
		// 频率不高（要求两人同一瞬间互打），但它是**确定存在**的：
		// 只要两人互相点，就可能发生。
		//
		// # 修法：升序一次锁齐
		//
		// `ORDER BY user_id FOR UPDATE` 让 PG **按主键顺序**加锁，
		// 于是任意两个挑战事务的加锁序列都一致 → 不可能互等。
		//
		// ⚠️ 为什么不能用「先锁小的那个」这种应用层判断：
		// 那需要把比较结果带进后续所有分支，而 `grantWallet` 内部
		// 还会再 UPDATE 同一行。**一处有序预锁**比**处处记得有序**可靠。
		//
		// 只锁两个：`userID`（挑战者）与 `ownerID`（被挑战者）。
		// 钱包是本事务唯一会跨用户触碰的资源
		// （`user_daily_challenges` / `defenses` 的 UPDATE 不跨用户）。
		//
		// ⚠️ 第 126 轮：这次调用已上移到**计数器读取之前**（见事务开头）。
		// 走到这里时 counters 与 wallets 均已持锁，下方 `grantWallet`
		// 不会再引入任何新锁。
		stolen := map[string]int64{}
		if in.Won && ownerStolen < DefenseStolenLimit {
			// 窃取 10% 战力等价资源
			loot := domain.ComputeLoot(GeneratedPowerLevel(power), 2, 10, 10, 0)
			for k, v := range loot {
				if v <= 0 {
					continue
				}
				take := v / 10
				if take > 0 {
					stolen[k] = take
					// 从对方扣除，扣不动就跳过（不强制负值）
					//
					// ⚠️ 第 81 轮：**只吞「余额不足」**，其余错误必须上抛。
					//
					// 原来是无差别 `delete(stolen, k)` —— 而
					// `grantWallet` 内部是这样的：
					//
					//	UPDATE user_wallets SET coin = coin + $2 … RETURNING coin   ← 已生效
					//	INSERT INTO wallet_flows …                                    ← 这里可能失败
					//
					// 所以它在**两个不同位置**返回错误：
					//
					//  (a) `pgx.ErrNoRows` → 余额不足     → 应当跳过（设计意图）
					//  (b) UPDATE 成功、`insert flow` 失败 → **钱已经扣了**
					//
					// (b) 被当成 (a) 吞掉之后：事务照常提交 →
					// **对方少了钱、流水没记录、挑战者什么也没拿到**。
					// 三方全不一致，且没有任何错误日志。
					//
					// 更糟的一层：数据库连接断了、网络抖了、约束被别的改动破坏了 ——
					// 全部被静默解释成「他没钱」，而真故障被彻底掩盖。
					//
					// 修法：`ErrBadInput`（余额不足 / 未知货币）是**业务拒绝**，
					// 可以跳过；其余是**基础设施失败**，上抛让事务回滚。
					if err := s.grantWallet(ctx, tx, ownerID, map[string]int64{k: -take},
						"defense_stolen", defenseID); err != nil {
						if errors.Is(err, ErrBadInput) {
							delete(stolen, k)
							continue
						}
						return fmt.Errorf("steal %s from %d: %w", k, ownerID, err)
					}
				}
			}
			// 记录被偷
			if _, err := tx.Exec(ctx, `
				UPDATE user_daily_challenges SET stolen_times = stolen_times + 1
				 WHERE user_id = $1 AND challenge_date = $2`, ownerID, today); err != nil {
				return err
			}
		}
		// 胜负战绩与「能否偷钱」独立：被偷满每日上限后挑战者赢了，
		// 防线仍应记 1 胜；wins / losses 两处都带 owner_id 防 IDOR。
		if in.Won {
			if _, err := tx.Exec(ctx,
				`UPDATE defenses SET wins = wins + 1 WHERE id = $1 AND owner_id = $2`,
				defenseID, ownerID); err != nil {
				return err
			}
		} else {
			if _, err := tx.Exec(ctx,
				`UPDATE defenses SET losses = losses + 1 WHERE id = $1 AND owner_id = $2`,
				defenseID, ownerID); err != nil {
				return err
			}
		}

		if len(stolen) > 0 {
			if err := s.grantWallet(ctx, tx, userID, stolen, "defense_reward", defenseID); err != nil {
				return err
			}
		}
		// 种子在 ValidateChallengeInput 里已校验过（可解析、非负、≤2^63-1），
		// 这里解析回 int64 落库；若仍失败说明校验被绕过，按原样上抛。
		seedVal, err := challengeSeedValue(in.Seed)
		if err != nil {
			return err
		}
		stolenJSON, err := json.Marshal(stolen)
		if err != nil {
			return fmt.Errorf("marshal stolen loot: %w", err)
		}
		if _, err := tx.Exec(ctx, `
			INSERT INTO defense_challenges (defense_id, challenger_id, seed, won, duration_ms,
			                                hp_left_pct, replay_hash, settled, loot)
			VALUES ($1,$2,$3,$4,$5,$6,$7,TRUE,$8)`,
			defenseID, userID, seedVal, in.Won, in.DurationMs, in.HPLeftPct, in.ReplayHash, stolenJSON); err != nil {
			return fmt.Errorf("record challenge: %w", err)
		}
		if _, err := tx.Exec(ctx, `
			UPDATE user_daily_challenges SET attempts = attempts + 1
			 WHERE user_id = $1 AND challenge_date = $2`, userID, today); err != nil {
			return err
		}

		res = ChallengeResult{
			Won: in.Won, Stolen: stolen, Owner: ownerName, Power: power,
			MyAttempts: attempts + 1, OwnerStolenToday: ownerStolen,
		}
		return nil
	})
	return res, err
}

// ChallengeHistoryItem 是玩家挑战历史的一行（2026-10-30 实质优化第 18 轮）。
type ChallengeHistoryItem struct {
	ID            int64          `json:"id"`
	DefenseID     int64          `json:"defense_id"`
	DefenseName   string         `json:"defense_name"`
	OwnerNickname string         `json:"owner_nickname"`
	OwnerPower    int64          `json:"owner_power"`
	Won           bool           `json:"won"`
	DurationMs    int            `json:"duration_ms"`
	HpLeftPct     int            `json:"hp_left_pct"`
	Loot          map[string]int `json:"loot"`
	CreatedAt     time.Time      `json:"created_at"`
}

// MyChallengeHistory 返回当前玩家最近的防线挑战记录。
//
// 此前玩家只能看到**最近一次**挑战结果（客户端本地保存），
// 历史记录完全没有入口 —— 想回顾「昨天挑战谁赢了、偷了多少」
// 只能靠记忆。这里补上服务端权威的历史列表。
//
// 注意：防线被删除时挑战记录会随 `ON DELETE CASCADE` 消失，
// 这是可接受的（对手防线已不存在，回看没有意义）。
func (s *Service) MyChallengeHistory(ctx context.Context, userID int64, limit int) ([]ChallengeHistoryItem, error) {
	limit = clampLimit(limit, 20, 50)
	rows, err := s.pool.Query(ctx, `
		SELECT dc.id, dc.defense_id, COALESCE(d.name, ''), COALESCE(u.nickname, ''),
		       d.power, dc.won, dc.duration_ms, dc.hp_left_pct, dc.loot, dc.created_at
		FROM defense_challenges dc
		JOIN defenses d ON d.id = dc.defense_id
		LEFT JOIN users u ON u.id = d.owner_id
		WHERE dc.challenger_id = $1
		ORDER BY dc.created_at DESC
		LIMIT $2`, userID, limit)
	if err != nil {
		return nil, fmt.Errorf("my challenge history: %w", err)
	}
	defer rows.Close()

	out := []ChallengeHistoryItem{}
	for rows.Next() {
		var it ChallengeHistoryItem
		var lootRaw []byte
		if err := rows.Scan(&it.ID, &it.DefenseID, &it.DefenseName, &it.OwnerNickname,
			&it.OwnerPower, &it.Won, &it.DurationMs, &it.HpLeftPct, &lootRaw, &it.CreatedAt); err != nil {
			return nil, fmt.Errorf("scan challenge history: %w", err)
		}
		if err := json.Unmarshal(lootRaw, &it.Loot); err != nil {
			return nil, fmt.Errorf("unmarshal challenge loot: %w", err)
		}
		out = append(out, it)
	}
	return out, rows.Err()
}

// DefenseChallengeItem 是「我的防线被挑战」历史的一行（2026-10-31 新一轮第 3 轮）。
type DefenseChallengeItem struct {
	ID                 int64  `json:"id"`
	DefenseID          int64  `json:"defense_id"`
	DefenseName        string `json:"defense_name"`
	ChallengerNickname string `json:"challenger_nickname"`
	// Won 是**挑战者**是否获胜。防守方视角：won=true 表示「我的防线被攻破」。
	Won        bool           `json:"won"`
	DurationMs int            `json:"duration_ms"`
	HpLeftPct  int            `json:"hp_left_pct"` // 挑战者剩余防线血量百分比
	Loot       map[string]int `json:"loot"`        // 被偷走的东西
	CreatedAt  time.Time      `json:"created_at"`
}

// MyDefenseChallenges 返回当前玩家「我的防线被挑战」的历史记录。
//
// 挑战记录此前只有**挑战者**能看（`MyChallengeHistory`）：防守方布置防线后，
// 谁挑战了我、攻没攻破、被偷了什么，玩家完全看不到 ——
// 防线被反复偷资源却没有反馈，等于「布置防线」对玩家是单向黑盒。
// 这里补上防守方视角：按 `defenses.owner_id` 过滤，命中
// `idx_defense_challenges_defense`（defense_id 首列）索引。
//
// 与 `MyChallengeHistory` 同口径：防线被删除时记录随 `ON DELETE CASCADE`
// 消失（防线已不存在，回看没有意义）。
func (s *Service) MyDefenseChallenges(ctx context.Context, userID int64, limit int) ([]DefenseChallengeItem, error) {
	limit = clampLimit(limit, 20, 50)
	rows, err := s.pool.Query(ctx, `
		SELECT dc.id, dc.defense_id, COALESCE(d.name, ''), COALESCE(u.nickname, ''),
		       dc.won, dc.duration_ms, dc.hp_left_pct, dc.loot, dc.created_at
		FROM defense_challenges dc
		JOIN defenses d ON d.id = dc.defense_id
		LEFT JOIN users u ON u.id = dc.challenger_id
		WHERE d.owner_id = $1
		ORDER BY dc.created_at DESC
		LIMIT $2`, userID, limit)
	if err != nil {
		return nil, fmt.Errorf("my defense challenges: %w", err)
	}
	defer rows.Close()

	out := []DefenseChallengeItem{}
	for rows.Next() {
		var it DefenseChallengeItem
		var lootRaw []byte
		if err := rows.Scan(&it.ID, &it.DefenseID, &it.DefenseName, &it.ChallengerNickname,
			&it.Won, &it.DurationMs, &it.HpLeftPct, &lootRaw, &it.CreatedAt); err != nil {
			return nil, fmt.Errorf("scan defense challenges: %w", err)
		}
		if err := json.Unmarshal(lootRaw, &it.Loot); err != nil {
			return nil, fmt.Errorf("unmarshal defense challenge loot: %w", err)
		}
		out = append(out, it)
	}
	return out, rows.Err()
}

func (s *Service) dailyChallengeCountersTx(ctx context.Context, tx txType, userID int64) (attempts, stolen int, err error) {
	// ⚠️ 第 98 轮：`challenge_date` 由 **Go** 决定，与每日任务 / 签到 / 商城同一个口径。
	// 详见 dailyChallengeCounters 上方的说明。
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")
	err = tx.QueryRow(ctx, `
		INSERT INTO user_daily_challenges (user_id, challenge_date, attempts, stolen_times)
		VALUES ($1, $2, 0, 0)
		ON CONFLICT (user_id, challenge_date) DO UPDATE SET challenge_date = $2
		RETURNING attempts, stolen_times`, userID, today).Scan(&attempts, &stolen)
	return attempts, stolen, err
}

// GeneratedPowerLevel 由战力反推一个"等价关卡"用于计算窃取掉落。
// 战力与关卡的映射是线性的：power 0 ≈ 第 1 关，power 20000 ≈ 第 100 关。
func GeneratedPowerLevel(power int64) domain.GeneratedLevel {
	id := int(power / 200)
	if id < 1 {
		id = 1
	}
	if id > domain.TotalLevels {
		id = domain.TotalLevels
	}
	return domain.CachedLevel(id)
}
