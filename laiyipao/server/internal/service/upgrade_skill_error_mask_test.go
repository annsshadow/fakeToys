// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// UpgradeSkill 的错误分类：基础设施故障不得伪装成业务错误。
//
// # 缺陷
//
// 两条 Scan 把**任何**错误都报成可读的业务错误：
//
//	SELECT level FROM user_skills ... FOR UPDATE  →  ErrBadInput「技能 N 未拥有」
//	UPDATE user_skills ... RETURNING level          →  ErrBadInput「升级失败（等级可能已被并发推满）」
//
// 但只有 pgx.ErrNoRows（行不存在 / 条件更新 0 行）才是业务原因。
// 连接断开、表被锁死、语句超时、触发器异常……同样落进这两个分支，
// 客户端收到 400 而不是 5xx：
//
//   - 客户端不会重试（400 的语义是「你请求错了」），一次瞬时故障被当成终态；
//   - 运维在看板上看不到 5xx / 503，故障被计成「玩家乱点」。
//
// 与 SignIn 只认 23505、ChallengeDefense 窃取只吞「余额不足」是同一口径：
// 判据落在**错误码**上，而不是「跑了没成功就当业务失败」。

import (
	"context"
	"errors"
	"testing"
)

func TestUpgradeSkillDoesNotMaskInfraErrorsAsBadInput(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"coin": 100000})

	var skillID int
	if err := ts.pool.QueryRow(ctx,
		`SELECT skill_id FROM user_skills WHERE user_id = $1 ORDER BY skill_id LIMIT 1`, uid).
		Scan(&skillID); err != nil {
		t.Fatalf("读玩家技能失败：%v", err)
	}

	t.Run("读技能行失败", func(t *testing.T) {
		ts.renameTable(t, "user_skills", "user_skills_masked")
		defer ts.renameTable(t, "user_skills_masked", "user_skills")

		_, err := ts.UpgradeSkill(ctx, uid, int64(skillID))
		if err == nil {
			t.Fatalf("技能表不可读时升级却成功了")
		}
		t.Logf("实际错误：%v", err)
		if errors.Is(err, ErrBadInput) {
			t.Errorf("读技能行失败被报成业务错误 ErrBadInput（客户端会当成「技能未拥有」不再重试）：%v", err)
		}
	})

	t.Run("写技能行失败", func(t *testing.T) {
		ts.exec(t, `CREATE OR REPLACE FUNCTION t229_boom() RETURNS trigger AS $f$
			BEGIN RAISE EXCEPTION 't229 injected failure'; END
			$f$ LANGUAGE plpgsql`)
		ts.exec(t, `CREATE TRIGGER t229_boom BEFORE UPDATE ON user_skills
			FOR EACH ROW EXECUTE FUNCTION t229_boom()`)

		_, err := ts.UpgradeSkill(ctx, uid, int64(skillID))
		if err == nil {
			t.Fatalf("写入被触发器打断时升级却成功了")
		}
		t.Logf("实际错误：%v", err)
		if errors.Is(err, ErrBadInput) {
			t.Errorf("写技能行失败被报成业务错误 ErrBadInput（客户端会当成「已满级/并发推满」不再重试）：%v", err)
		}
	})
}
