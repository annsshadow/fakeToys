// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// 玩家侧路径 id 的 int4 上界（t940 审计，与后台 parseAdminPathID 同源问题）。
//
// # 缺陷
//
// `upgradeSkill` / `claimTask` 用 `strconv.Atoi` 解析路径 id，只判了下界
// （或完全不判）。2^31 在 64 位平台上能装进 int，随后作为 int4 参数进 SQL：
//
//	POST /api/v1/me/skills/2147483648/upgrade
//	POST /api/v1/tasks/2147483648/claim
//	→ 500 unable to encode 2147483648 into binary format for int4
//
// 本质是输入非法，应该是 400，而不是把运维/客户端的拼写错误报成服务内部错误。

import (
	"testing"

	"github.com/gofiber/fiber/v3"
)

func TestE2EPlayerPathIDsBeyondInt32AreRejected(t *testing.T) {
	e := newE2E(t)
	_, tok := e.loginGuest(t, "pathidbound_player", "路径上界")

	// math.MaxInt32 + 1：32 位 int 装不下的第一个值。
	const huge = "2147483648"

	t.Run("技能升级", func(t *testing.T) {
		st, body := e.post(t, "/api/v1/me/skills/"+huge+"/upgrade", tok, nil)
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界技能 id 应 400，实际 %d %v", st, body)
		}
	})
	t.Run("任务领取", func(t *testing.T) {
		st, body := e.post(t, "/api/v1/tasks/"+huge+"/claim", tok, nil)
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界任务 id 应 400，实际 %d %v", st, body)
		}
	})
}
