// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// t657：玩家写资产端点（升级技能/熔炼/洗练）的 handler 层幂等验收。
//
// service 层 asset_idempotency_test.go 覆盖的是幂等方法本体；本文件覆盖
// handler 层新增的三件事（service 测试看不见）：
//   - 读 Idempotency-Key 并选 Idem 分支（带 key 才走）；
//   - 指纹拼接含 path 里的 id（升级/洗练的 skill/gem id 不在 body 里）——
//     同 key 换 id 必须 409，否则一次重放会张冠李戴升错技能；
//   - 无 key 走老路径（老客户端零影响，连发两次仍各执行一次）。

import (
	"context"
	"fmt"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"
)

func assetE2EKey(t *testing.T) string {
	t.Helper()
	return fmt.Sprintf("t657-%s-%d", t.Name(), time.Now().UnixNano())
}

// 带 key 连发两次升级 → 第二次是重放、响应逐字节相同、只升一级只扣一次钱。
func TestE2EAssetIdemUpgradeWithKeyReplaysOnce(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "asset_idem_up")

	// 新号礼包含 skill 1；给足 coin 避免余额不足掩盖幂等行为。
	e.exec(t, `INSERT INTO user_skills (user_id, skill_id) VALUES ($1, 1) ON CONFLICT DO NOTHING`, uid)
	e.exec(t, `UPDATE user_wallets SET coin = 999999999 WHERE user_id = $1`, uid)

	path := "/api/v1/me/skills/1/upgrade"
	key := assetE2EKey(t)
	first := postIdem(t, e, path, tok, key, map[string]any{})
	second := postIdem(t, e, path, tok, key, map[string]any{})

	if first.status != fiber.StatusOK || second.status != fiber.StatusOK {
		t.Fatalf("两次升级都应 200，实际 %d / %d（first=%s second=%s）",
			first.status, second.status, first.body, second.body)
	}
	if !second.replay {
		t.Fatalf("第二次升级应标记重放（X-Idempotent-Replay），实际不是")
	}
	if string(second.body) != string(first.body) {
		t.Fatalf("重放响应应逐字节相同\nfirst=%s\nsecond=%s", first.body, second.body)
	}
	var level int
	if err := e.pool.QueryRow(context.Background(),
		`SELECT level FROM user_skills WHERE user_id = $1 AND skill_id = 1`, uid).Scan(&level); err != nil {
		t.Fatalf("读技能等级失败：%v", err)
	}
	if level != 2 {
		t.Fatalf("带 key 两次升级应只升到 2 级，实际 %d", level)
	}
}

// 指纹含 path id：同 key 换一个技能 → 409，绝不重放旧技能的响应。
func TestE2EAssetIdemUpgradeSameKeyDifferentSkillConflicts(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "asset_idem_conflict")
	e.exec(t, `INSERT INTO user_skills (user_id, skill_id) VALUES ($1, 1), ($1, 4) ON CONFLICT DO NOTHING`, uid)
	e.exec(t, `UPDATE user_wallets SET coin = 999999999 WHERE user_id = $1`, uid)

	key := assetE2EKey(t)
	if r := postIdem(t, e, "/api/v1/me/skills/1/upgrade", tok, key, map[string]any{}); r.status != fiber.StatusOK {
		t.Fatalf("首次升级应 200，实际 %d：%s", r.status, r.body)
	}
	r := postIdem(t, e, "/api/v1/me/skills/4/upgrade", tok, key, map[string]any{})
	if r.status != fiber.StatusConflict {
		t.Fatalf("同 key 换技能应 409，实际 %d：%s", r.status, r.body)
	}
	if r.replay {
		t.Fatalf("409 不能被标成重放")
	}
}

// 无 key 走老路径：连发两次各执行一次（旧代码红锚点，证明幂等键是唯一去重机制）。
func TestE2EAssetIdemUpgradeKeylessKeepsLegacy(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "asset_idem_keyless")
	e.exec(t, `INSERT INTO user_skills (user_id, skill_id) VALUES ($1, 1) ON CONFLICT DO NOTHING`, uid)
	e.exec(t, `UPDATE user_wallets SET coin = 999999999 WHERE user_id = $1`, uid)

	for i := 0; i < 2; i++ {
		r := postIdem(t, e, "/api/v1/me/skills/1/upgrade", tok, "", map[string]any{})
		if r.status != fiber.StatusOK {
			t.Fatalf("第 %d 次无 key 升级应 200，实际 %d：%s", i+1, r.status, r.body)
		}
		if r.replay {
			t.Fatalf("无 key 请求不该被标成重放")
		}
	}
	var level int
	if err := e.pool.QueryRow(context.Background(),
		`SELECT level FROM user_skills WHERE user_id = $1 AND skill_id = 1`, uid).Scan(&level); err != nil {
		t.Fatalf("读技能等级失败：%v", err)
	}
	if level != 3 {
		t.Fatalf("无 key 两次升级应到 3 级，实际 %d", level)
	}
}
