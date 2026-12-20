// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// asset_idempotency.go — t657：玩家写资产端点的幂等键。
//
// # 解决什么
//
// UpgradeSkill / SynthesizeSkills / WashGem 三个写资产端点，同一请求重放
// （客户端网络重试、401 刷新后重发、连点）会重复执行：升级扣两次钱、
// 熔炼第二次报「材料不足」、洗练扣两张券。它们已有的并发守卫（行锁 /
// 条件 UPDATE）只保证「并发不越界」，不区分「同一请求的两次投递」与
// 「两次合法操作」——后者必须各执行一次。
//
// # 为什么复用 admin_idempotency_keys 而不是新建表
//
// 仓库已有一套完整的幂等设施（service/idempotency.go 的 RunIdempotent +
// 迁移 00027 的 admin_idempotency_keys），语义与需求逐条吻合：
// 同 key 同请求体重放第一次响应、并发同 key 恰好一次、24h 窗口、业务失败
// 随事务回滚、键空间按 endpoint 隔离。BuyIdem（玩家商城购买）已经按同一
// 口径复用了这张表，并在注释里写明「表名是历史命名，机制与调用方无关」。
// 新建第二张表只会造成两套清理/冲突语义漂移，故沿用同一套。
//
// # 键空间
//
// 复用 (endpoint, key) 主键，endpoint 把 uid 编进去做调用方隔离：
// `player.skill.upgrade:<uid>` / `player.skill.synthesize:<uid>` /
// `player.gem.wash:<uid>`。不同用户即使生成相同 key 也不会互相重放。
//
// # 响应
//
// fn(tx) 必须在**同一个事务**里完成「业务写 + 读回响应所需数据」，返回
// 完整响应对象；RunIdempotent 把它 json.Marshal 后存下来，重放时**原样**
// 返回这些字节。因此 upgradeSkill 的 beforeBuild 必须在升级前读进事务，
// synthesize 的 build / washGem 的 GemView 必须在写后同事务读回——否则
// 重放会拿到与第一次不同的响应。
//
// # 缓存策略
//
// 只缓存成功响应；业务失败（fn 返回 error）时整个事务回滚，不留幂等记录，
// 重试干净重来。与 RunIdempotent 既有语义一致（不缓存 5xx/业务错误）。

import (
	"context"
	"fmt"

	"github.com/jackc/pgx/v5"
)

// UpgradeSkillIdem 是 UpgradeSkill 的幂等版本。
// key 为空时调用方必须走原 UpgradeSkill（保持老路径零变化）。
func (s *Service) UpgradeSkillIdem(ctx context.Context, userID, skillID int64,
	key, reqHash string) (body []byte, replayed bool, err error) {

	if skillID <= 0 {
		return nil, false, fmt.Errorf("%w: 技能 id 非法 %d", ErrBadInput, skillID)
	}
	endpoint := fmt.Sprintf("player.skill.upgrade:%d", userID)
	return s.RunIdempotent(ctx, endpoint, key, reqHash, func(tx pgx.Tx) (any, error) {
		// 升级前构筑快照：必须在写之前、同事务内读，供 beforePower 与 afterPower 共用。
		beforeBuild, _, err := s.loadBuildSnapshotFullOn(ctx, tx, userID)
		if err != nil {
			return nil, err
		}
		beforePower := computePower(beforeBuild)
		level, err := s.upgradeSkillTx(ctx, tx, userID, skillID)
		if err != nil {
			return nil, err
		}
		afterPower := ComputePowerAfterSkillUpgrade(beforeBuild, skillID, level)
		// 升级后余额：同事务读，扣费已入账；energy 按投影（不写库）。
		w, err := s.walletInTx(ctx, tx, userID)
		if err != nil {
			return nil, err
		}
		// 键序与路由 upgradeSkill 的 c.JSON 一致（encoding/json 对 map 按键排序），
		// 保证「带 key 的第一次响应」与「不带 key 的响应」逐字节相同。
		return map[string]any{
			"skill_id":     skillID,
			"level":        level,
			"wallet":       w,
			"power_before": beforePower,
			"power_after":  afterPower,
			"power_method": "service.ComputePowerFor(build) / domain.computePower",
			"power_snapshot": map[string]any{
				"applicable": true,
				"before":     beforePower,
				"after":      afterPower,
				"method":     "service.ComputePowerFor(build) / domain.computePower",
			},
		}, nil
	})
}

// SynthesizeSkillsIdem 是 SynthesizeSkills 的幂等版本。
func (s *Service) SynthesizeSkillsIdem(ctx context.Context, userID int64, aID, bID int64,
	key, reqHash string) (body []byte, replayed bool, err error) {

	// 与 SynthesizeSkills 的前置校验、顺序抹平保持一致。
	if aID <= 0 || bID <= 0 {
		return nil, false, fmt.Errorf("%w: 技能 id 非法 %d/%d", ErrBadInput, aID, bID)
	}
	if aID == bID {
		return nil, false, fmt.Errorf("%w: 熔炼需要两个不同的技能", ErrBadInput)
	}
	lo, hi := aID, bID
	if lo > hi {
		lo, hi = hi, lo
	}
	endpoint := fmt.Sprintf("player.skill.synthesize:%d", userID)
	return s.RunIdempotent(ctx, endpoint, key, reqHash, func(tx pgx.Tx) (any, error) {
		output, err := s.synthesizeSkillsTx(ctx, tx, userID, lo, hi)
		if err != nil {
			return nil, err
		}
		// 熔炼改了技能与槽位，同事务读回 build 供响应（与 handler 无 key 路径一致）。
		build, _, err := s.loadBuildSnapshotFullOn(ctx, tx, userID)
		if err != nil {
			return nil, err
		}
		return map[string]any{"output": output, "build": build}, nil
	})
}

// WashGemIdem 是 WashGem 的幂等版本。
func (s *Service) WashGemIdem(ctx context.Context, userID, gemID int64,
	key, reqHash string) (body []byte, replayed bool, err error) {

	if gemID < 1 {
		return nil, false, fmt.Errorf("%w: 宝石 ID 非法", ErrBadInput)
	}
	endpoint := fmt.Sprintf("player.gem.wash:%d", userID)
	return s.RunIdempotent(ctx, endpoint, key, reqHash, func(tx pgx.Tx) (any, error) {
		// ownTx=false：复用幂等事务，扣券 + 重 roll 与幂等记录同提交。
		if err := s.washGemTx(ctx, tx, userID, gemID, false); err != nil {
			return nil, err
		}
		g, err := s.gemViewInTx(ctx, tx, userID, gemID)
		if err != nil {
			return nil, err
		}
		return map[string]any{"gem": g}, nil
	})
}

// walletInTx 在给定事务里读钱包（含道具余额），用于幂等响应。
// energy 按 LoadWalletReadOnly 同一公式投影，不写库——避免幂等事务里
// 掺入与业务无关的 regen 写；值与玩家随后拉 /wallet 看到的一致。
func (s *Service) walletInTx(ctx context.Context, tx pgx.Tx, userID int64) (Wallet, error) {
	var w Wallet
	intervalSecs := int64(walletEnergyPerInterval.Seconds())
	if err := tx.QueryRow(ctx, `
		SELECT coin, gem,
		       GREATEST(energy, LEAST($2::int,
		         energy + GREATEST(0, FLOOR(EXTRACT(EPOCH FROM (now() - energy_updated_at)) / $3))::int)),
		       keys, energy_updated_at
		  FROM user_wallets WHERE user_id = $1`,
		userID, walletEnergyMax, intervalSecs).
		Scan(&w.Coin, &w.Gem, &w.Energy, &w.Keys, &w.EnergyUpdatedAt); err != nil {
		return Wallet{}, fmt.Errorf("幂等响应读钱包: %w", err)
	}
	tokens, err := s.tokenBalanceInTx(ctx, tx, userID, WalletTokenKinds)
	if err != nil {
		return Wallet{}, err
	}
	w.Tokens = tokens
	return w, nil
}

// tokenBalanceInTx 是 TokenBalance 的 tx 变体（同口径：未买过的道具补 0）。
func (s *Service) tokenBalanceInTx(ctx context.Context, tx pgx.Tx, userID int64, tokens []string) (map[string]int64, error) {
	out := map[string]int64{}
	if len(tokens) == 0 {
		return out, nil
	}
	rows, err := tx.Query(ctx,
		`SELECT token, balance FROM user_tokens WHERE user_id = $1 AND token = ANY($2)`,
		userID, tokens)
	if err != nil {
		return nil, fmt.Errorf("幂等响应读道具: %w", err)
	}
	defer rows.Close()
	for rows.Next() {
		var tok string
		var bal int64
		if err := rows.Scan(&tok, &bal); err != nil {
			return nil, err
		}
		out[tok] = bal
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	for _, tok := range tokens {
		if _, ok := out[tok]; !ok {
			out[tok] = 0
		}
	}
	return out, nil
}
