// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/csv"
	"encoding/json"
	"errors"
	"fmt"
	"strconv"
	"sync"
	"time"

	"github.com/jackc/pgx/v5"
)

// AdminUserDetailResp 是后台「玩家详情」抽屉的响应（2026-10-21 P5-7）。
//
// # 为什么需要它
//
// 此前后台**只能看到用户列表的一行**：昵称、状态、战力、两个货币、验真计数。
// 而运营真正要回答的问题往往是：
//
//   - 「这个人最近打了什么？」→ 战报
//   - 「他的钱去哪了？」→ 钱包流水
//   - 「他的构筑是什么？为什么打不过第 40 关？」→ 构筑快照
//   - 「他被验真验出不匹配了吗？哪几局？」→ 验真明细
//
// 这四件事**都要单独去别处查**，而「去别处查」的第一步往往是
// 「先在列表里找到这个人」—— 于是运营只能靠 user_id 手工拼 URL。
//
// 一个**不能看的玩家详情**比没有这个功能更糟：它让运营以为「没有信息」
// 意味着「没有问题」。
type AdminUserDetailResp struct {
	// User 是列表那一行（含验真计数）。
	User AdminUserView `json:"user"`
	// Wallet 是当前余额（含道具）。
	Wallet map[string]int64 `json:"wallet"`
	// MasteryNodes 是已点亮的专精节点 id。
	MasteryNodes []int `json:"mastery_nodes"`
	// EquippedSkills 是出战槽位的技能 id（按槽位顺序，-1 = 空）。
	EquippedSkills []int `json:"equipped_skills"`
	// EquippedEquipment 是已装配的装备 id。
	EquippedEquipment []int `json:"equipped_equipment"`
	// RecentBattles 是最近 10 场战报。
	RecentBattles []AdminBattleView `json:"recent_battles"`
	// Verifications 是最近 10 条验真记录（谁验的、结论是什么）。
	Verifications []AdminVerificationView `json:"verifications"`
	// FlowCount 是钱包流水的条数（用于「有没有流水」这个问题的快答）。
	FlowCount int `json:"flow_count"`
	// Defense 是玩家的防线（未设置防线时为 null）（2026-10-31 新一轮第 31 轮）。
	Defense *AdminDefenseView `json:"defense"`
	// BanRecords 是最近 20 条封禁/解封审计（2026-11-01 新一轮第 58 轮）。
	// 运营打开用户详情能看到「为什么被封、谁封的、什么时候解的」。
	BanRecords []AdminBanRecordView `json:"ban_records"`
	// RecentFlows 是最近 10 条钱包流水（2026-11-01 新一轮第 66 轮）。
	// 回答「钱去哪了 / 钱从哪来」—— 不止有 flow_count 这个数字。
	RecentFlows []AdminUserFlowView `json:"recent_flows"`
}

// AdminUserFlowView 是一条钱包流水（玩家详情视角）。
type AdminUserFlowView struct {
	Currency  string    `json:"currency"`
	Delta     int64     `json:"delta"`
	Balance   int64     `json:"balance"`
	Reason    string    `json:"reason"`
	CreatedAt time.Time `json:"created_at"`
}

// AdminBanRecordView 是一条封禁/解封审计记录。
type AdminBanRecordView struct {
	Action    string          `json:"action"` // ban_user / unban_user
	Username  string          `json:"username"`
	Reason    json.RawMessage `json:"reason"` // detail 原样（{reason: "..."}）
	CreatedAt time.Time       `json:"created_at"`
}

// AdminVerificationView 是一条验真记录。
type AdminVerificationView struct {
	ID         int64     `json:"id"`
	BattleID   int64     `json:"battle_id"`
	VerifierID *int64    `json:"verifier_id"`
	AdminID    *int64    `json:"admin_verifier_id"`
	Expected   string    `json:"expected_hash"`
	Actual     string    `json:"actual_hash"`
	Matched    bool      `json:"matched"`
	CreatedAt  time.Time `json:"created_at"`
}

// AdminUserDetail 读一个玩家的详情。
//
// # 并发形状（2026-10-24）
//
// 曾经的 12 次往返全程串行（用户行 1 + LoadWallet 3 + LoadMastery 2 +
// Loadout 1 + equipment 1 + AdminListBattles 2 + verifications 1 +
// 流水 1）——后台每开一个玩家详情多等约 10 个 RTT。第 2)~7) 段互不依赖，
// 用 WaitGroup 并发（pgxpool 并发安全；唯一的写 regen 只碰 user_wallets，
// 与其余段读的表不重叠）。
//
// 错误语义保持不变：
//   - 用户行段**保持顺序执行**——它的 `ErrNotFound`→404 必须确定，
//     不能被其他段的错误抢先；
//   - 其余段的错误按**段序**收集、按段序优先返回——与改动前
//     「逐段串行返回第一个错误」完全一致，不因调度顺序改变用户可见的错误。
func (s *Service) AdminUserDetail(ctx context.Context, userID int64) (AdminUserDetailResp, error) {
	out := AdminUserDetailResp{}

	// 1) + 1b) 用户行与验真计数必须在**同一快照**里完成。
	//
	// F2（t34，2026-12-16）：此前这两条查询是各自独立的隐式单语句事务
	// （READ COMMITTED，每条语句各拍各的快照）。若并发删除恰好落在两条查询
	// 之间 —— A 读到用户仍存在，删除提交，B 基于删除后的 battle_records
	// 算出 0/0 —— 详情就会拼出一个「用户行在、验真却是 0/0」的矛盾 200，
	// 本该 404 的情形退化成空详情。
	//
	// 用 REPEATABLE READ 只读事务把两条查询钉在同一快照：
	//   - 用户在该快照可见 → A 成功，B 在同一快照算，结果自洽；
	//   - 用户在该快照不可见（并发删除已提交）→ A 直接 ErrNotFound → 404。
	// 绝不出现「A 见用户、B 见删除后」的混搭。
	//
	// 2)~11) 段仍走池并发：它们是非关键补充数据，不承担存在性判据。
	tx, err := s.pool.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.RepeatableRead, AccessMode: pgx.ReadOnly})
	if err != nil {
		return AdminUserDetailResp{}, fmt.Errorf("begin user detail snapshot: %w", err)
	}
	defer tx.Rollback(ctx) // 只读事务；错误路径靠它释放连接，commit 后再 rollback 是 no-op

	// 1) 列表那一行
	//
	// ⚠️ 查询与 `AdminListUsers` 的**第一段逐字同形**（同样的 JOIN）。
	// 验真计数是第二阶段、只查这一个用户（见下）：
	// 全表 GROUP BY 再 JOIN 会把全服聚合压到一次单用户请求上。
	var u AdminUserView
	err = tx.QueryRow(ctx, `
		SELECT u.id, u.nickname, u.is_guest, u.status,
		       COALESCE(p.max_stage, 0), COALESCE(p.level_exp, 0),
		       COALESCE(w.coin, 0), COALESCE(w.gem, 0),
		       u.created_at, u.last_login_at
		FROM users u
		LEFT JOIN user_progress p ON p.user_id = u.id
		LEFT JOIN user_wallets w ON w.user_id = u.id
		WHERE u.id = $1`, userID).
		Scan(&u.ID, &u.Nickname, &u.IsGuest, &u.Status, &u.MaxStage,
			&u.Power, &u.Coin, &u.Gem, &u.CreatedAt, &u.LastLoginAt)
	if err != nil {
		// ⚠️ 2026-10-21（二轮审计）：「不存在」与「查不了」必须分开。
		//
		// 此前一律包成普通错误 → `failErr` 不匹配任何哨兵 → **500**，
		// 于是「查一个不存在的用户」和「数据库挂了」返回同一种响应。
		//
		// 对照：同轮的 `AdminBattleDetail` 做了这个区分（运营端本来就能
		// 列全部战报，没有预言机要防），这里是对称的。
		if errors.Is(err, pgx.ErrNoRows) {
			return AdminUserDetailResp{}, fmt.Errorf("%w: 用户 %d 不存在", ErrNotFound, userID)
		}
		return AdminUserDetailResp{}, fmt.Errorf("load user detail: %w", err)
	}
	// 1b) 验真计数：只聚合这一个用户的战报（与 AdminListUsers 第二阶段同形，
	// 关联路径 replay_verifications → battle_records 的 owner 才是被验人）。
	// 聚合在零行时返回 0/0，不需要 COALESCE。
	if err := tx.QueryRow(ctx, `
		SELECT COUNT(*), COUNT(*) FILTER (WHERE NOT rv.matched)
		FROM replay_verifications rv
		JOIN battle_records br ON br.id = rv.battle_id
		WHERE br.user_id = $1`, userID).
		Scan(&u.VerifyChecked, &u.VerifyMismatched); err != nil {
		return AdminUserDetailResp{}, fmt.Errorf("verify stats: %w", err)
	}
	if err := tx.Commit(ctx); err != nil {
		return AdminUserDetailResp{}, fmt.Errorf("commit user detail snapshot: %w", err)
	}
	out.User = u

	// 2)~10) 并发段（9 段）。段序 = 曾经的串行执行顺序；errs[i] 非 nil 即该段失败，
	// wg.Wait() 后按序优先返回——与串行版的「第一个错误」一致。
	//
	// 并发上限（t333 / t304 C2）：9 段同时开跑最坏会占 9 条池连接，而默认池只有
	// DB_MAX_CONNS=10 条；两个后台详情并发就把池占满，在 DB_ACQUIRE_TIMEOUT 后
	// 返回 503，并把玩家请求挤到排队。这里用带缓冲 channel 当信号量，
	// 上限见 adminUserDetailSegLimit（与池大小相关，不写死 9）。
	sem := make(chan struct{}, adminUserDetailSegLimit(s.Cfg().DBMaxConns))
	var (
		wg            sync.WaitGroup
		wallet        Wallet
		nodes         []int
		skillIDs      []int
		equipmentIDs  []int
		battles       []AdminBattleView
		verifications []AdminVerificationView
		flowCount     int
		defense       *AdminDefenseView
		banRecords    []AdminBanRecordView
		recentFlows   []AdminUserFlowView
		errs          [9]error
	)
	seg := func(i int, fn func()) {
		wg.Add(1)
		go func() {
			defer wg.Done()
			sem <- struct{}{}
			defer func() { <-sem }()
			fn()
		}()
	}

	// 2) 钱包（**只读**：GET 不写库，体力按公式投影）
	//
	// 2026-10-25（R3，LY-GAP-2）：原先走 LoadWallet，会顺手做体力 regen 的
	// UPDATE——读端点带写副作用（readonly 运营账号绕过写门、读副本会失败、
	// 审计出现无主动触发的写入）。改走 LoadWalletReadOnly：同一公式投影，
	// 显示值与玩家侧结算后一致，但不落库。
	seg(0, func() {
		var err error
		wallet, err = s.LoadWalletReadOnly(ctx, userID)
		if err != nil {
			// G2（R131 审计）：第 1 段已经证明用户**存在**；钱包行是建号流程
			// 后补的，缺行 ≠ 用户不存在。旧实现把 LoadWalletReadOnly 的
			// ErrNotFound 原样上抛，被 failErr 映射成 404 —— 运营看到的是
			// 「这个玩家不存在」，而实际只是「他的钱包还没建」。
			// 用户存在就给零值钱包继续返回；其他错误（连接/扫描）仍然 fail-loud。
			if errors.Is(err, ErrNotFound) {
				wallet = Wallet{}
				return
			}
			errs[0] = fmt.Errorf("load user wallet: %w", err)
		}
	})

	// 3) 专精节点
	seg(1, func() {
		var err error
		_, nodes, err = s.LoadMastery(ctx, userID)
		if err != nil {
			errs[1] = fmt.Errorf("load user mastery: %w", err)
		}
	})

	// 4) 出战槽位
	seg(2, func() {
		var err error
		skillIDs, err = s.Loadout(ctx, userID)
		if err != nil {
			errs[2] = fmt.Errorf("load user loadout: %w", err)
		}
	})

	// 5) 装备
	seg(3, func() {
		rows, err := s.pool.Query(ctx,
			`SELECT equipment_id FROM user_equipment WHERE user_id = $1 AND equipped ORDER BY slot`, userID)
		if err != nil {
			errs[3] = fmt.Errorf("load user equipment: %w", err)
			return
		}
		defer rows.Close()
		for rows.Next() {
			var id int
			if err := rows.Scan(&id); err != nil {
				errs[3] = err
				return
			}
			equipmentIDs = append(equipmentIDs, id)
		}
		// 迭代中途断连必须报错。少了这句，装备列表会「安静地」只返回前半截，
		// 而运营看到的是一份完整的 200 —— 他会以为这个玩家只装了 2 件装备。
		if err := rows.Err(); err != nil {
			errs[3] = fmt.Errorf("load user equipment: %w", err)
		}
	})

	// 6) 最近战报
	seg(4, func() {
		var err error
		battles, _, err = s.AdminListBattles(ctx, userID, 0, 10, false, 0, nil, nil, "")
		if err != nil {
			errs[4] = fmt.Errorf("load user battles: %w", err)
		}
	})

	// 7) 最近验真记录
	seg(5, func() {
		// 原 SQL 用 `verifier_id = $1 OR battle_id IN (...)`：OR 无法用
		// (verifier_id, id DESC) 索引，且优化器只能倒扫主键再逐行过滤。
		// 拆成「我发起的」与「我的战报被验的」两路，各自按 id DESC 取
		// TOP 10 后 UNION（不是 UNION ALL：同一行同时命中两路时原 OR
		// 语义只出一次，UNION 去重保住这一点），最后统一排序 LIMIT 10。
		// 两路都直接取全部列、不再回表 —— 回表版本的计划里外层会变成
		// Seq Scan，反而比原查询更慢。
		vrows, err := s.pool.Query(ctx, `
		WITH mine AS (
		    SELECT id, battle_id, verifier_id, admin_verifier_id,
		           expected_hash, actual_hash, matched, created_at
		    FROM replay_verifications
		    WHERE verifier_id = $1
		    ORDER BY id DESC LIMIT 10
		), battles AS (
		    SELECT rv.id, rv.battle_id, rv.verifier_id, rv.admin_verifier_id,
		           rv.expected_hash, rv.actual_hash, rv.matched, rv.created_at
		    FROM replay_verifications rv
		    WHERE rv.battle_id IN (SELECT id FROM battle_records WHERE user_id = $1)
		    ORDER BY rv.id DESC LIMIT 10
		)
		SELECT * FROM (
		    SELECT * FROM mine
		    UNION
		    SELECT * FROM battles
		) u
		ORDER BY id DESC LIMIT 10`, userID)
		if err != nil {
			errs[5] = fmt.Errorf("load user verifications: %w", err)
			return
		}
		defer vrows.Close()
		for vrows.Next() {
			var v AdminVerificationView
			if err := vrows.Scan(&v.ID, &v.BattleID, &v.VerifierID, &v.AdminID,
				&v.Expected, &v.Actual, &v.Matched, &v.CreatedAt); err != nil {
				errs[5] = err
				return
			}
			verifications = append(verifications, v)
		}
		// 同 equipment 段：半份验真记录比报错更危险——「没有不匹配记录」
		// 与「没读到不匹配记录」在页面上长得一模一样。
		if err := vrows.Err(); err != nil {
			errs[5] = fmt.Errorf("load user verifications: %w", err)
		}
	})

	// 8) 流水总条数 + 最近 10 条流水（**同一条语句、同一快照**）。
	//
	// 两个字段描述同一集合：flow_count 是全量条数，recent_flows 是它按
	// id DESC 的前 10 行。分成两段并发查询时，一次插入恰好落在两次快照
	// 之间，响应就会出现「共 1 条」却列 10 行的自相矛盾（t70）。
	// COUNT(*) OVER () 在 LIMIT 之前对全量窗口计数，一次扫描同时拿到两者。
	seg(6, func() {
		rows, err := s.pool.Query(ctx, `
			SELECT currency, delta, balance, reason, created_at, COUNT(*) OVER () AS total
			FROM wallet_flows
			WHERE user_id = $1
			ORDER BY id DESC LIMIT 10`, userID)
		if err != nil {
			errs[6] = fmt.Errorf("load user flows: %w", err)
			return
		}
		defer rows.Close()
		for rows.Next() {
			var v AdminUserFlowView
			var total int64
			if err := rows.Scan(&v.Currency, &v.Delta, &v.Balance, &v.Reason, &v.CreatedAt, &total); err != nil {
				errs[6] = err
				return
			}
			flowCount = int(total)
			recentFlows = append(recentFlows, v)
		}
		if err := rows.Err(); err != nil {
			errs[6] = fmt.Errorf("load user flows: %w", err)
		}
	})

	// 9) 防线（2026-10-31 新一轮第 31 轮）：未设置防线时保持 nil。
	seg(7, func() {
		var v AdminDefenseView
		var shielded *time.Time
		var updated time.Time
		err := s.pool.QueryRow(ctx,
			`SELECT d.id, d.owner_id, u.nickname, d.name, d.power, d.element_coverage,
			        d.mastery_done, d.wins, d.losses, d.shielded_until, d.updated_at,
			        d.snapshot_hash
			 FROM defenses d JOIN users u ON u.id = d.owner_id
			 WHERE d.owner_id = $1`, userID).
			Scan(&v.ID, &v.OwnerID, &v.OwnerName, &v.Name, &v.Power, &v.ElementCoverage,
				&v.MasteryDone, &v.Wins, &v.Losses, &shielded, &updated, &v.SnapshotHash)
		if errors.Is(err, pgx.ErrNoRows) {
			return // 没有防线不是错误
		}
		if err != nil {
			errs[7] = fmt.Errorf("load user defense: %w", err)
			return
		}
		v.ShieldedUntil = shielded
		v.UpdatedAt = updated
		defense = &v
	})

	// 10) 封禁/解封记录（2026-11-01 新一轮第 58 轮）。
	// 后台审计的 target 是用户 id 字符串（ban_user/unban_user）。
	seg(8, func() {
		rows, err := s.pool.Query(ctx,
			`SELECT action, username, detail, created_at
			 FROM admin_audit_logs
			 WHERE action IN ('ban_user','unban_user') AND target = $1
			 ORDER BY id DESC LIMIT 20`, strconv.FormatInt(userID, 10))
		if err != nil {
			errs[8] = fmt.Errorf("load user ban records: %w", err)
			return
		}
		defer rows.Close()
		for rows.Next() {
			var v AdminBanRecordView
			var detail []byte
			if err := rows.Scan(&v.Action, &v.Username, &detail, &v.CreatedAt); err != nil {
				errs[8] = err
				return
			}
			v.Reason = json.RawMessage(detail)
			banRecords = append(banRecords, v)
		}
		if err := rows.Err(); err != nil {
			errs[8] = fmt.Errorf("load user ban records: %w", err)
		}
	})

	wg.Wait()
	for _, err := range errs {
		if err != nil {
			return AdminUserDetailResp{}, err
		}
	}

	// 主行快照是锚点（t67）：2) 钱包段与 9) 防线段各自又读了一次
	// user_wallets / users，而 User.Coin/Gem、User.Nickname 已经在快照里。
	// 两次读之间的扣费、发放或改名会让同一个 200 响应里出现两套互相矛盾
	// 的值（例如 user.coin=100 而 wallet.coin=0）。这两段是补充展示数据，
	// 不承担存在性判据，所以不把它们并进快照事务（那会牺牲并发），
	// 只把重复的展示字段钉回主行快照。
	wallet.Coin, wallet.Gem = out.User.Coin, out.User.Gem
	if defense != nil {
		defense.OwnerName = out.User.Nickname
	}

	out.Wallet = map[string]int64{
		"coin":   wallet.Coin,
		"gem":    wallet.Gem,
		"energy": wallet.Energy,
		"keys":   wallet.Keys,
	}
	out.MasteryNodes = nodes
	out.EquippedSkills = skillIDs
	out.EquippedEquipment = equipmentIDs
	out.RecentBattles = battles
	out.Verifications = verifications
	out.FlowCount = flowCount
	out.Defense = defense
	out.BanRecords = banRecords
	out.RecentFlows = recentFlows

	return out, nil
}

// adminUserDetailSegLimit 是详情请求 9 段并发的连接上限。
//
// 背景（t304 第四轮审计 C2）：单请求最坏同时占 9 条连接，默认池只有
// DB_MAX_CONNS=10；两个后台详情并发就把池占满，在 DB_ACQUIRE_TIMEOUT 后 503，
// 同时把玩家请求挤到排队。
//
// 口径：最多用池的一半再减一（至少 1 条）：
//   - 一半：留一半给玩家请求与其它后台页；
//   - 再减一：详情前段还有一条快照事务连接，同一管理员可能同时开着别的标签页。
//
// DB_MAX_CONNS=10 → 4；=4 → 1。不写死段数，池调大时并发自动变大。
func adminUserDetailSegLimit(dbMaxConns int32) int {
	if dbMaxConns <= 0 {
		return 1
	}
	if limit := int(dbMaxConns)/2 - 1; limit > 1 {
		return limit
	}
	return 1
}

// AdminExportUserFlows 导出单个用户的全部钱包流水 CSV（UTF-8 BOM）。
//
// 详情抽屉只展示最近 10 条流水，运营审计「这个玩家的钱从哪来/去哪了」
// 需要全量明细（2026-11-01 新一轮第 82 轮）。
func (s *Service) AdminExportUserFlows(ctx context.Context, userID int64) ([]byte, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT id, currency, delta, balance, reason, ref_id, created_at
		 FROM wallet_flows
		 WHERE user_id = $1
		 ORDER BY id DESC LIMIT 100001`, userID)
	if err != nil {
		return nil, fmt.Errorf("export user flows: %w", err)
	}
	defer rows.Close()

	buf := s.newExportBuffer()
	buf.WriteString("\xEF\xBB\xBF")
	w := csv.NewWriter(buf)
	header := []string{"id", "currency", "delta", "balance", "reason", "ref_id", "created_at"}
	if err := w.Write(header); err != nil {
		return nil, fmt.Errorf("write csv header: %w", err)
	}

	n := 0
	for rows.Next() {
		n++
		var (
			id, delta, balance int64
			currency, reason   string
			refID              *int64
			createdAt          time.Time
		)
		if err := rows.Scan(&id, &currency, &delta, &balance, &reason, &refID, &createdAt); err != nil {
			return nil, fmt.Errorf("scan export user flow: %w", err)
		}
		ref := ""
		if refID != nil {
			ref = strconv.FormatInt(*refID, 10)
		}
		rec := []string{
			strconv.FormatInt(id, 10),
			currency,
			strconv.FormatInt(delta, 10),
			strconv.FormatInt(balance, 10),
			reason,
			ref,
			createdAt.UTC().Format(time.RFC3339),
		}
		if err := writeCSVRow(w, rec); err != nil {
			return nil, fmt.Errorf("write csv row: %w", err)
		}
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if n > adminExportMaxRows {
		return nil, exportTooLarge(n)
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return nil, fmt.Errorf("flush csv: %w", err)
	}
	return buf.Bytes(), nil
}
