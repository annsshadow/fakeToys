// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 验真的**唯一**实现 —— 玩家侧与运营侧共用。
//
// ## 为什么抽出来
//
// 验真此前只有玩家侧一条路径（`POST /api/v1/battle/verify`）。
// 要让运营也能发起（`POST /admin/battles/:id/verify`）时，如果各写一份，
// 就会出现两份「比对 + 落库」逻辑 —— 而它们必须在**每一个细节上**一致
// （读哪些列、怎么比、往哪张表写、`matched` 怎么算）。
// 两份实现只要有一处漂移，就是「玩家验真和运营验真给出不同结论」，
// 而这种 bug 极难发现。
//
// 所以这里抽一个共用实现，差异只有「验真人是谁」。
//
// ## 这个机制到底证明了什么（诚实标注）
//
// 比对的是 `replay_verifications` 记下的 `expected_hash`
// 与提交方给的 `actual_hash` 是否相同。
//
// `expected_hash` 是**结算时客户端自己报上来的**。所以：
//
//   - 如果提交方是**诚实的重算者**（小程序验证页会用
//     `replay as runReplay` 重跑引擎），不匹配就确实证明了分数被篡改。
//   - 如果提交方是**原始作弊客户端**，它可以随便报一个相同的 hash 让结果「一致」。
//
// 也就是说：**这个机制防的是「改数据不改凭证」，不是「从一开始就伪造」**。
// 后者要靠别的手段（服务端重算）—— 那需要把 TS 引擎移植到 Go，
// 属于另一个量级的工程。
//
// 之前 `service.go` 里把这件事记成了「验真一致率」，读起来像是后者；
// 实际是前者。注释留在原地，别再被误读。

import (
	"context"
	"errors"
	"fmt"
	"strconv"
	"time"

	"github.com/jackc/pgx/v5"
)

// verifier 标识「这次验真是谁做的」。
//
// 玩家与运营在**两张不同的表**里（users / admin_users），
// 所以要分开两个字段；migration 00011 加了 CHECK 保证恰好一个非空。
type verifier struct {
	// userID 非 0 时写 verifier_id，否则写 admin_verifier_id
	userID  int64
	adminID int64
	isAdmin bool
}

func userVerifier(id int64) verifier  { return verifier{userID: id} }
func adminVerifier(id int64) verifier { return verifier{adminID: id, isAdmin: true} }

// recordVerification 把一条验真结果写进 replay_verifications。
//
// R48：写入位置由调用方决定（池或事务）。运营验真时它与审计同一事务，
// 所以这里收一个最小 execer 而不是固定用 s.pool。
func (s *Service) recordVerification(ctx context.Context, q auditExecer, v verifier, battleID int64, expected, actual string, matched bool) error {
	//
	// 2026-10-21（P3-5）：**幂等**。
	//
	// 此前这里是无条件 INSERT —— 同一场战报重复验真 200 次就写 200 行
	// （`middleware.go` 的限流注释里记着这个实测事实）。
	//
	// 后果不是「表大了点」：
	//   1. 写放大：限流只是缓解，不是幂等；
	//   2. **统计口径被污染**：后台的「验真一致率」是 checked/mismatched
	//      两个计数，同一局验 20 次，分母就多 19；
	//   3. 真正的结论（「这一局对不上」）被 200 条几乎一样的记录淹没。
	//
	// 幂等的定义：同一场战报 + 同一个验真者 + **同一个 actual_hash**
	// → 只算一条。
	//
	// 「同一个 actual_hash」是关键：换了哈希提交是**新信息**
	// （可能推翻了之前的结论），必须留下。
	//
	// 唯一索引建在 `COALESCE(verifier_id, admin_verifier_id)` 上 ——
	// 因为二者恰好一个非空，而 NULL 在唯一索引里「都算相等」，
	// 直接用两个原始列会让**所有 admin 验真**互相冲突。
	// （migration 00017）
	//
	// ⚠️ 2026-10-21（00018）：ON CONFLICT 的目标**必须与部分索引逐字一致**
	// （含 WHERE 谓词）。
	//
	// 00017 用的是 `COALESCE(verifier_id, admin_verifier_id)` ——
	// 它把 `users.id` 与 `admin_users.id` **两个独立的 ID 空间折叠成一个数**，
	// 于是「运营（id=1）与玩家（id=1）验同一场战报的同一哈希」会互相冲突，
	// 运营那一行被 `DO NOTHING` **静默丢弃**，而接口照样返回 matched=true。
	//
	// 00018 拆成两个部分索引，各自只覆盖自己那类验真者；
	// 这里对应地分成两条 INSERT。
	tag, err := q.Exec(ctx, insertVerificationSQL(v), insertVerificationArgs(v, battleID, expected, actual, matched)...)
	if err != nil {
		return fmt.Errorf("record verification: %w", err)
	}
	if tag.RowsAffected() == 0 {
		// 重复的验真 —— 不是错误，是**同一条结论**。
		// 返回 nil 让调用方照常拿到 VerifyResult（结论不变）。
		return nil
	}
	return nil
}

// insertVerificationSQL 按验真者类型选对应的 INSERT。
//
// 两条 SQL 的差别只有「冲突目标 + 谓词」——
// 00018 的两个部分索引各自只覆盖自己那类验真者。
func insertVerificationSQL(v verifier) string {
	if v.isAdmin {
		return `INSERT INTO replay_verifications
		   (battle_id, verifier_id, admin_verifier_id, expected_hash, actual_hash, matched)
		 VALUES ($1,NULL,$2,$3,$4,$5)
		 ON CONFLICT (battle_id, admin_verifier_id, actual_hash) WHERE verifier_id IS NULL
		 DO NOTHING`
	}
	return `INSERT INTO replay_verifications
		   (battle_id, verifier_id, admin_verifier_id, expected_hash, actual_hash, matched)
		 VALUES ($1,$2,NULL,$3,$4,$5)
		 ON CONFLICT (battle_id, verifier_id, actual_hash) WHERE admin_verifier_id IS NULL
		 DO NOTHING`
}

// insertVerificationArgs 是 insertVerificationSQL 的配套参数。
func insertVerificationArgs(v verifier, battleID int64, expected, actual string, matched bool) []any {
	if v.isAdmin {
		return []any{battleID, v.adminID, expected, actual, matched}
	}
	return []any{battleID, v.userID, expected, actual, matched}
}

// compareAndRecord 是验真的共用实现。
//
// 流程刻意与旧实现逐字一致（读同一批列、同一个比较、同一张表），
// 这样玩家侧的行为**不会因为这次抽取而发生任何变化**。
//
// # ⚠️ 第 75 轮：补上归属校验
//
// 原来只有 `WHERE br.id = $1` —— 没有 `user_id` 过滤。
// `v.userID` 只被用来**记录**「谁验的」，不参与**授权**读哪条战报。
//
// `battle_records.id` 是连续 BIGSERIAL，任何注册用户都能遍历，
// 于是任何人都能：读到任意一局的 level_id / seed / expected_hash，
// 并往 `replay_verifications` 里写进自己发的 actual_hash。
//
// 后果不是理论问题：`GetReplay` 与本函数读的是**同一批列**，
// 而 `GetReplay` 还多返回一个完整的 `build_snapshot`
// （别人的装备、词缀、技能等级）。
//
// # 为什么运营侧不受影响
//
// 运营本来就需要跨玩家查战报（`adm.Post("/battles/:id/verify")`），
// 所以 `isAdmin` 时**不加** user_id 过滤——
// 归属校验的语义是「玩家只能验自己的」，不是「只有管理员能查」。
//
// # 为什么这不破坏「验真要公开数据」的设计
//
// `GetReplay` 的注释说「这些都是服务端权威数据，公开是设计使然
// （否则无人能验真）」—— 那句话说的是**数据内容**，
// 不是**谁的**。你验证自己的对局本来就不需要读别人的。
func (s *Service) compareAndRecord(ctx context.Context, v verifier, battleID int64, actualHash string,
	audit ...AdminAuditCtx) (VerifyResult, error) {
	// actual_hash 的长度上界（第 75 轮）。
	//
	// 结算面早就有这道校验（`maxReplayHashLen = 64`，
	// battle_collections.go 的 validateReportCollections），
	// 而验真面**没有** —— 同一个语义的字段，两条路径两道不同的规矩。
	//
	// BodyLimit 是 1MB，而 `replay_verifications.actual_hash` 是 TEXT，
	// 所以一个合法 token 就能写近 1MB 进来，且每次验真一条。
	//
	// 上界取 64：引擎产出的是 `hex16(fnv1a64(...))` = 16 个十六进制字符，
	// 64 是给「将来换哈希算法」留的余量，与结算面同值。
	const maxVerifyHashLen = 64
	if len(actualHash) > maxVerifyHashLen {
		return VerifyResult{}, fmt.Errorf("%w: replay_hash 长 %d 字符，上限 %d",
			ErrBadInput, len(actualHash), maxVerifyHashLen)
	}

	if actualHash == "" {
		return VerifyResult{}, fmt.Errorf("%w: replay_hash 不能为空", ErrBadInput)
	}

	// 归属过滤：玩家侧限定 `br.user_id = 验真人`。
	//
	// ⚠️ 用 `AND br.user_id = $2` 而不是「先查再比」——
	// 后者会先告诉攻击者「这局存在」再告诉他「不是你的」，
	// 变成一个可用来**探测他人战报是否存在**的预言机。
	sql := `SELECT br.level_id, COALESCE(bt.seed, 0), br.replay_hash, br.created_at
	          FROM battle_records br
	          LEFT JOIN battle_tokens bt ON bt.id = br.battle_token_id
	          WHERE br.id = $1`
	args := []any{battleID}
	if !v.isAdmin {
		sql += ` AND br.user_id = $2`
		args = append(args, v.userID)
	}
	var r VerifyResult
	var createdAt time.Time
	var seed int64
	// created_at 是 timestamptz 而非 text —— 扫 string 失败会得到
	// 「扫到零值」而不是「扫不到战报」，两者必须区分。
	err := s.pool.QueryRow(ctx, sql, args...).
		Scan(&r.LevelID, &seed, &r.Expected, &createdAt)
	if errors.Is(err, pgx.ErrNoRows) {
		// 「不存在」与「不是你的」返回**同一个**错误（第 75 轮）。
		//
		// 分开报错就等于给攻击者一个预言机：
		// `ErrNotFound` = 这局存在，`ErrForbidden` = 这局存在且属于别人。
		// 有了后者就能二分/顺序遍历出「某个 id 是否存在」，
		// 在连续 BIGSERIAL 上那是一条 O(1) 的信息。
		return VerifyResult{}, fmt.Errorf("%w: battle %d", ErrNotFound, battleID)
	}
	if err != nil {
		return VerifyResult{}, fmt.Errorf("load battle %d for verify: %w", battleID, err)
	}
	r.RecordedAt = createdAt.UTC().Format(timeFormat)
	r.BattleID = battleID
	// Seed 用字符串下发：int64 可能超过 2^53，作为 JSON number 会被 JS 解析成错的
	// 值。客户端与运营拿到的必须是同一个 seed，否则重算出来的哈希必然不同 ——
	// 那会被记成「不匹配」，而责任其实在序列化上。
	r.Seed = strconv.FormatInt(seed, 10)
	r.Actual = actualHash
	r.Matched = r.Expected == actualHash

	// R48：运营验真是一次**管理动作** —— `replay_verifications` 里那一行
	// 可能成为「这局对不上」的指控证据。审计此前在 handler 提交后补写、
	// 失败只打日志，于是可以出现「结论已入库、但没人知道是谁在何时判的」。
	// 有审计上下文时，验真记录与审计同一事务；玩家侧（无 audit）保持
	// 原来的单条写入语义，不给玩家验真增加额外失败面。
	if len(audit) > 0 {
		if err := s.DB.Tx(ctx, func(tx txType) error {
			if err := s.recordVerification(ctx, tx, v, battleID, r.Expected, r.Actual, r.Matched); err != nil {
				return err
			}
			return s.AuditTx(ctx, tx, audit[0], "verify_replay",
				strconv.FormatInt(battleID, 10), AuditVerificationDetail(r))
		}); err != nil {
			return VerifyResult{}, err
		}
		return r, nil
	}
	if err := s.recordVerification(ctx, s.pool, v, battleID, r.Expected, r.Actual, r.Matched); err != nil {
		return VerifyResult{}, err
	}
	return r, nil
}

// VerifyReplay 玩家侧验真。
//
// ⚠️ 本函数**不重算**哈希 —— 比对的是「提交方报的」与「结算时记的」。
// 详见本文件头「这个机制到底证明了什么」。
func (s *Service) VerifyReplay(ctx context.Context, userID, battleID int64, actualHash string) (VerifyResult, error) {
	return s.compareAndRecord(ctx, userVerifier(userID), battleID, actualHash)
}

// AdminVerifyReplay 运营侧验真。
//
// 补上的是「能采取行动的人，唯一能主动发起验真」这一段。
// 参数与返回值与玩家侧**完全一致**，因为它们做的是同一件事。
//
// R48：审计（谁、何时、对哪场、结论）与验真记录同一事务；
// handler 通过 audit 传入带 IP 的上下文。
func (s *Service) AdminVerifyReplay(ctx context.Context, adminID, battleID int64, actualHash string,
	audit ...AdminAuditCtx) (VerifyResult, error) {
	ctxs := audit
	if len(ctxs) == 0 {
		ctxs = []AdminAuditCtx{{AdminID: adminID}}
	}
	return s.compareAndRecord(ctx, adminVerifier(adminID), battleID, actualHash, ctxs...)
}

// auditVerificationDetail 供审计日志用的明细。
//
// 运营发起的验真会同时写 `admin_audit_logs`（谁、何时、对哪场、结论），
// 因为这是一次**管理动作**，审计轨迹要独立于统计表存在。
func AuditVerificationDetail(r VerifyResult) map[string]any {
	return map[string]any{
		"battle_id":  r.BattleID,
		"level_id":   r.LevelID,
		"matched":    r.Matched,
		"expected":   r.Expected,
		"actual":     r.Actual,
		"seed":       r.Seed,
		"recordedAt": r.RecordedAt,
	}
}
