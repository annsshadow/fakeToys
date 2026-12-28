// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"fmt"
	"strings"

	"github.com/jackc/pgx/v5"

	"github.com/laiyipao/server/internal/domain"
)

// MaxActiveSlots 是主动技能槽上限（4 基础 + 最多 8 个专精额外插槽）。
// 实际可用槽位由玩家专精 extra_slot 节点动态决定，见 ActiveSlotsFor。
const MaxActiveSlots = 12

// skillRules 是技能升级规则的包级实例。
//
// ⚠️ 这里**不再定义**等级上限、系数、费用 —— 那些在
// `domain/skillrules.go`（`domain.DefaultSkillRules()`）。
//
// 为什么不留在 service：费用与系数都必须让客户端看见
// （按钮要显示费用、战斗要算伤害），而 `cmd/vectors` 只能导出 domain。
// 规则放 domain 才能进契约夹具、被跨端守卫比对 ——
// 这正是 `score_rules` 当初的做法（那次修的是 5 处跨端硬编码）。
// 在 service 和 TS 各留一份常量，就是同一个坑。
var skillRules = domain.DefaultSkillRules()

// MaxSkillLevel 是技能等级上限（转发 domain，供本包内使用）。
const MaxSkillLevel = domain.MaxSkillLevel

// ActiveSlotsFor 返回玩家的主动技能槽数量：基础 4 + 专精额外插槽。
// 与 LoadBuildSnapshot 下发 active_slots 共用同一份计算，防止两处漂移。
func (s *Service) ActiveSlotsFor(ctx context.Context, userID int64) (int, error) {
	extra, err := s.ExtraSlots(ctx, userID)
	if err != nil {
		return 0, err
	}
	active := int(domain.ActiveSlots) + int(extra)
	if active > MaxActiveSlots {
		active = MaxActiveSlots
	}
	return active, nil
}

// SaveLoadoutInput 是保存出战技能配置。
type SaveLoadoutInput struct {
	// SkillIDs 按槽位顺序排列，索引即 slot（0..玩家可用主动槽-1）。
	// 允许稀疏（中间为 0 表示空槽），但不允许重复。
	SkillIDs []int `json:"skill_ids"`
}

// SaveLoadout 保存出战技能配置。
//
// 为什么必须有这个接口（而不是只在前端存）：
//  1. 回放哈希依赖技能槽位。槽位存在哪、前端还是后端，
//     决定了重放方能否重建同一份战斗 —— 必须由服务端裁决。
//  2. 防线值守（I-5）会用「当前出战配置」冻结快照，同样需要权威来源。
//
// 槽位变化会影响回放哈希，因此这里只允许**显式调用**时变更，
// 且每次变更都会写审计日志。
func (s *Service) SaveLoadout(ctx context.Context, userID int64, in SaveLoadoutInput) ([]int, error) {
	// 1) 校验：长度、重复、越界
	if len(in.SkillIDs) > MaxActiveSlots {
		return nil, fmt.Errorf("%w: 最多 %d 个主动技能槽，收到 %d", ErrBadInput, MaxActiveSlots, len(in.SkillIDs))
	}
	activeSlots, err := s.ActiveSlotsFor(ctx, userID)
	if err != nil {
		return nil, err
	}
	if len(in.SkillIDs) > activeSlots {
		return nil, fmt.Errorf("%w: 当前只有 %d 个主动技能槽（基础 %d + 专精额外 %d），收到 %d 个槽位",
			ErrBadInput, activeSlots, domain.ActiveSlots, activeSlots-int(domain.ActiveSlots), len(in.SkillIDs))
	}
	seen := map[int]bool{}
	for i, id := range in.SkillIDs {
		if id == 0 {
			continue // 空槽
		}
		if seen[id] {
			return nil, fmt.Errorf("%w: 技能 %d 重复出现在多个槽位", ErrBadInput, id)
		}
		seen[id] = true
		_ = i
	}

	err = s.DB.Tx(ctx, func(tx txType) error {
		// 整组替换必须先拿玩家行锁：否则两条并发保存的 DELETE 都只看见旧行，
		// 后提交者的 DELETE 看不见先提交者新插入的槽位，两次提交会被合并成
		// 一个谁都没要求过的构筑（见 lockUserForBuildWrite）。
		if err := lockUserForBuildWrite(ctx, tx, userID); err != nil {
			return err
		}
		// 2) 技能必须已解锁且为主动技能 —— 一条 `= ANY` 取回 kind
		// （第 17 轮）。之前逐技能 SELECT：5 个槽最坏 5 次往返。
		// 校验顺序保持入参槽位序：先查「未解锁」，再查「被动」，
		// 用户可见错误与旧实现一致（第一个违规的技能按槽位序报出）。
		slotIDs := make([]int, 0, len(in.SkillIDs))
		for _, id := range in.SkillIDs {
			if id != 0 {
				slotIDs = append(slotIDs, id)
			}
		}
		kindOf := map[int]string{}
		if len(slotIDs) > 0 {
			krows, err := tx.Query(ctx, `
				SELECT us.skill_id, s.kind
				  FROM user_skills us
				  JOIN skills s ON s.id = us.skill_id
				 WHERE us.user_id = $1 AND us.skill_id = ANY($2)`, userID, slotIDs)
			if err != nil {
				return fmt.Errorf("load skill kinds: %w", err)
			}
			for krows.Next() {
				var id int
				var kind string
				if err := krows.Scan(&id, &kind); err != nil {
					krows.Close()
					return fmt.Errorf("scan skill kinds: %w", err)
				}
				kindOf[id] = kind
			}
			krows.Close()
			if err := krows.Err(); err != nil {
				return fmt.Errorf("iterate skill kinds: %w", err)
			}
			for _, id := range in.SkillIDs {
				if id == 0 {
					continue
				}
				kind, unlocked := kindOf[id]
				if !unlocked {
					return fmt.Errorf("%w: 技能 %d 未解锁", ErrBadInput, id)
				}
				if kind != "active" {
					return fmt.Errorf("%w: 技能 %d 是被动，不占主动槽", ErrBadInput, id)
				}
			}
		}

		// 3) 全量替换槽位 —— multi-row INSERT（≤ MaxActiveSlots 行，第 17 轮）。
		if _, err := tx.Exec(ctx, `DELETE FROM user_skill_slots WHERE user_id = $1`, userID); err != nil {
			return fmt.Errorf("clear slots: %w", err)
		}
		if len(slotIDs) > 0 {
			ins := `INSERT INTO user_skill_slots (user_id, slot, skill_id) VALUES `
			args := make([]any, 0, len(in.SkillIDs)*3)
			first := true
			for slot, id := range in.SkillIDs {
				if id == 0 {
					continue
				}
				if !first {
					ins += ","
				}
				first = false
				ins += fmt.Sprintf("($%d,$%d,$%d)", len(args)+1, len(args)+2, len(args)+3)
				args = append(args, userID, slot, id)
			}
			if _, err := tx.Exec(ctx, ins, args...); err != nil {
				return fmt.Errorf("insert slots: %w", err)
			}
		}

		// 4) 审计：槽位变更必须可追溯（它直接影响回放哈希的可复现性）。
		// ⚠️ admin_id 必须写 NULL 而不是 0：该列有指向 admin_users(id) 的外键，
		// 写 0 触发 23503。列可空，NULL 即「玩家自助操作，非管理员」。
		// ⚠️ detail 列是 JSONB：历史上这里写的是 "slots=1,2,3" 裸字符串 +
		// admin_id=0，两个错误叠加，PUT /me/loadout 此前必然 500。
		ids := make([]string, 0, len(in.SkillIDs))
		for _, id := range in.SkillIDs {
			ids = append(ids, fmt.Sprintf("%d", id))
		}
		if _, err := tx.Exec(ctx,
			`INSERT INTO admin_audit_logs (admin_id, username, action, target, detail)
			 VALUES (NULL, $1, $2, $3, $4)`,
			fmt.Sprintf("user#%d", userID), "update_loadout",
			fmt.Sprintf("user#%d", userID), fmt.Sprintf("{\"slots\":[%s]}", strings.Join(ids, ","))); err != nil {
			return fmt.Errorf("audit log: %w", err)
		}
		return nil
	})
	if err != nil {
		return nil, err
	}
	return in.SkillIDs, nil
}

// UpgradeSkill 把一个已拥有的技能升一级，扣除金币。返回升级后的等级。
//
// ## 事务边界
//
// 「读等级 → 扣费 → 升级」必须在一个事务里，且扣费要**条件扣**。
// 分成两步的话，两个并发请求会都读到 level=1、都通过校验，
// 然后扣两次钱但只升一级。
// `grantWallet` 的负数分支用 `WHERE coin >= $3 RETURNING`，
// 余额不足时**不产生行**（`pgx.ErrNoRows`），所以「扣不到钱」这个分支
// 本身是原子的。
//
// ## 为什么要 `FOR UPDATE`
//
// 没有它，两个并发请求都读到 level=9、都算出费用 900、
// 都通过「未满级」校验、都扣钱，结果一个升到 10、另一个升到 11 ——
// 而 11 超过上限。扣费是原子的，但**读-判-写整体不是**。
//
// 升级时的 UPDATE 额外带 `AND level < $3` 做二次保险。
func (s *Service) UpgradeSkill(ctx context.Context, userID, skillID int64) (int, error) {
	if skillID <= 0 {
		return 0, fmt.Errorf("%w: 技能 id 非法 %d", ErrBadInput, skillID)
	}
	var newLevel int
	err := s.DB.Tx(ctx, func(tx txType) error {
		var e error
		newLevel, e = s.upgradeSkillTx(ctx, tx, userID, skillID)
		return e
	})
	if err != nil {
		return 0, err
	}
	return newLevel, nil
}

// upgradeSkillTx 是 UpgradeSkill 的事务体。抽出来供幂等路径
// （UpgradeSkillIdem 在 RunIdempotent 的 fn(tx) 里）共用，避免两份实现漂移。
// 前置校验（skillID<=0）留在调用方；事务体内只做「锁行→扣费→升级」。
func (s *Service) upgradeSkillTx(ctx context.Context, tx pgx.Tx, userID, skillID int64) (int, error) {
	var newLevel int
	var level int
	if err := tx.QueryRow(ctx,
		`SELECT level FROM user_skills WHERE user_id = $1 AND skill_id = $2 FOR UPDATE`,
		userID, skillID).Scan(&level); err != nil {
		// 只有「行不存在」才是业务原因。连接断开 / 表锁死 / 语句超时
		// 都落在这里，把它们报成 400「未拥有」会让客户端不再重试，
		// 也让故障在 5xx 指标里消失（与 SignIn 只认 23505 同一口径）。
		if errors.Is(err, pgx.ErrNoRows) {
			return 0, fmt.Errorf("%w: 技能 %d 未拥有", ErrBadInput, skillID)
		}
		return 0, fmt.Errorf("lock skill %d: %w", skillID, err)
	}
	if level >= skillRules.MaxLevel {
		return 0, fmt.Errorf("%w: 技能 %d 已是满级 %d", ErrBadInput, skillID, skillRules.MaxLevel)
	}
	if err := s.grantWallet(ctx, tx, userID,
		map[string]int64{"coin": -skillRules.CostFrom(level)},
		"skill_upgrade", skillID); err != nil {
		return 0, err
	}
	if err := tx.QueryRow(ctx,
		`UPDATE user_skills SET level = level + 1
		 WHERE user_id = $1 AND skill_id = $2 AND level < $3
		 RETURNING level`,
		userID, skillID, skillRules.MaxLevel).Scan(&newLevel); err != nil {
		if errors.Is(err, pgx.ErrNoRows) {
			return 0, fmt.Errorf("%w: 升级失败（等级可能已被并发推满）", ErrBadInput)
		}
		return 0, fmt.Errorf("upgrade skill %d: %w", skillID, err)
	}
	return newLevel, nil
}

// SkillLevels 返回玩家所有已拥有技能的等级（skill_id → level）。
//
// 客户端必须知道每个技能的等级才能算对伤害，而 I-6 要求重放时用**同一份**等级。
// 超出 [1, MaxLevel] 的值在此夹紧 —— 脏数据不该变成
// 一个客户端与服务端解释不同的伤害。
func (s *Service) SkillLevels(ctx context.Context, userID int64) (map[int]int, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT skill_id, level FROM user_skills WHERE user_id = $1`, userID)
	if err != nil {
		return nil, fmt.Errorf("load skill levels: %w", err)
	}
	defer rows.Close()
	out := make(map[int]int)
	for rows.Next() {
		var id, level int
		if err := rows.Scan(&id, &level); err != nil {
			return nil, err
		}
		out[id] = skillRules.ClampLevel(level)
	}
	return out, rows.Err()
}

// Loadout 返回当前出战槽位（按 slot 升序，空槽填 0，长度与玩家可用主动槽一致）。
func (s *Service) Loadout(ctx context.Context, userID int64) ([]int, error) {
	activeSlots, err := s.ActiveSlotsFor(ctx, userID)
	if err != nil {
		return nil, err
	}
	rows, err := s.pool.Query(ctx,
		`SELECT slot, skill_id FROM user_skill_slots WHERE user_id = $1 ORDER BY slot`, userID)
	if err != nil {
		return nil, fmt.Errorf("load slots: %w", err)
	}
	defer rows.Close()

	out := make([]int, activeSlots)
	for rows.Next() {
		var slot, id int
		if err := rows.Scan(&slot, &id); err != nil {
			return nil, err
		}
		if slot >= 0 && slot < activeSlots {
			out[slot] = id
		}
	}
	return out, rows.Err()
}
