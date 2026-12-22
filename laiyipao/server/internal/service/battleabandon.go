// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
)

// AbandonBattle 放弃一场未结算（含**已过期**）的战斗，并把**开战时扣掉的资源退回去**。
//
// # 为什么需要它（2026-10-21，P4-5）
//
// `StartBattle` 在**开战时**扣体力（`battle_start` 流水，ref_id = token id）。
// 而客户端此前**没有**任何放弃路径 —— `battle.vue` 的 `onUnload` 只停渲染器。
//
// 于是玩家中途退出（切后台被系统回收、误触返回、临时有事）：
//
//   - 体力**已经扣了**；
//   - 没有战报、没有奖励；
//   - 那枚开局凭证还在库里（`used_at IS NULL`），直到过期。
//
// 也就是「什么都没发生，但资源没了」。这与「打输了」完全不同 ——
// 打输了至少有战报、有星星、有掉落。
//
// # 过期的凭证（t174 ②）
//
// 旧实现拒绝放弃过期凭证，而库里又没有回收任务：
// 玩家过期即**永久损失**开战时扣的体力与复活币。
// 现在过期凭证可以（且应该）走同一条放弃路径把钱拿回来：
//
//   - 退款金额只认 `wallet_flows` 里开局那笔实扣（下面），
//     与「当前关卡价格」无关；
//   - 幂等由 `used_at` 的条件更新保证：退过一次再放弃直接报「这局已经结束了」；
//   - 退款后凭证被置为已用，它既不能结算（结算侧同样要求
//     `used_at IS NULL`）也不能再放弃，「退一次体力 + 再打一次」不成立。
//
// # 退什么
//
//   - **体力**：全额退，真值是 `wallet_flows` 里开局那笔实扣
//     （`battle_start` / ref_id = token id）。**没有流水 = 退 0**（t174 ③）：
//     0 体力关卡不写流水（`grantWallet` 对 delta==0 直接跳过），老数据也可能没有流水；
//     这两种情况若按当前价退，运营改过价就会凭空多退。
//   - **复活币**：如果这一局消耗了复活币，也退（同样只认流水）。
//
// # 不退什么
//
// 战报、星星、掉落 —— 因为本来就没有。
//
// # 幂等 / 竞争
//
// 开局凭证在放弃时被标记为已用（`used_at = now()`），
// 所以**同一枚凭证不能被放弃两次**，也不能「放弃后再结算」——
// 两者都在同一个事务里，靠 `used_at IS NULL` 的条件更新保证。
func (s *Service) AbandonBattle(ctx context.Context, userID int64, tokenID int64) (int64, error) {
	var refundedEnergy int64
	err := s.DB.Tx(ctx, func(tx txType) error {
		var usedAt *time.Time
		var expiresAt time.Time
		err := tx.QueryRow(ctx,
			`SELECT used_at, expires_at FROM battle_tokens
			 WHERE id = $1 AND user_id = $2`, tokenID, userID).
			Scan(&usedAt, &expiresAt)
		if err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 开局凭证 %d 不存在", ErrNotFound, tokenID)
			}
			return fmt.Errorf("read battle token: %w", err)
		}
		if usedAt != nil {
			// 已结算或已放弃 —— 不能再退一次。
			return fmt.Errorf("%w: 这局已经结束了", ErrBadInput)
		}
		// ⚠️ 过期的凭证**不再拒绝**（t174 ②）：直接走退款路径。
		// 读 expires_at 只为将来审计/提示保留；判定上不再区分过期与否。
		_ = expiresAt

		// 1) 标记凭证已用（条件更新：只有仍未使用的那枚才会被改到）
		tag, err := tx.Exec(ctx,
			`UPDATE battle_tokens SET used_at = now()
			 WHERE id = $1 AND user_id = $2 AND used_at IS NULL`, tokenID, userID)
		if err != nil {
			return fmt.Errorf("mark token used: %w", err)
		}
		if tag.RowsAffected() == 0 {
			// 别人（另一个请求）已经结算/放弃了这一局。
			return fmt.Errorf("%w: 这局已经结束了", ErrBadInput)
		}

		// 2) 退体力
		//
		// ⚠️ 真值只认 wallet_flows 里开局那笔实扣，不回退到 levels 的**当前**价格：
		//   - 0 体力关卡根本不写流水（grantWallet 对 delta==0 直接跳过）；
		//   - 老数据也可能没有流水。
		// 这两种情况若按当前价退，运营改过价就会凭空多退（t174 ③）。
		// 没有流水 = 没有可证明的扣减 = 退 0。
		//
		// SUM 在无行时是 NULL（不是 0）—— 必须区分「没有流水」与
		// 「流水恰好为 0」（有行但 delta=0 的边界数据）。
		var paid *int64
		if err := tx.QueryRow(ctx,
			`SELECT SUM(-delta) FROM wallet_flows
			 WHERE user_id = $1 AND currency = 'energy'
			   AND reason = 'battle_start' AND ref_id = $2`, userID, tokenID).Scan(&paid); err != nil {
			return fmt.Errorf("read energy spend: %w", err)
		}
		var refund int64
		if paid != nil {
			refund = *paid
		}
		if refund > 0 {
			if err := s.grantWallet(ctx, tx, userID,
				map[string]int64{"energy": refund}, "battle_abandon", tokenID); err != nil {
				return err
			}
			refundedEnergy = refund
		}

		// 3) 退复活币（如果这一局真的消耗了）
		//
		// 判定依据是 wallet_flows 里那条 `revive_token / battle_start /
		// ref_id = tokenID` 的流水 —— 与 `StartBattle` 扣币时写的是同一条路径。
		var spent int64
		if err := tx.QueryRow(ctx,
			`SELECT COALESCE(SUM(-delta), 0) FROM wallet_flows
			 WHERE user_id = $1 AND currency = 'revive_token'
			   AND reason = 'battle_start' AND ref_id = $2`, userID, tokenID).Scan(&spent); err != nil {
			return fmt.Errorf("read revive spend: %w", err)
		}
		if spent > 0 {
			if err := s.grantToken(ctx, tx, userID, "revive_token", spent, "battle_abandon", tokenID); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return 0, err
	}
	return refundedEnergy, nil
}
