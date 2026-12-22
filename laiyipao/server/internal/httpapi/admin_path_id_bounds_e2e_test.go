// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// 路径 id 的整数窄化（CodeQL: Incorrect conversion between integer types）。
//
// # 缺陷
//
// 四个 handler 都是 `strconv.ParseInt(..., 10, 64)` 之后直接 `int(id)`：
//
//	adminUpdateAnnouncement / adminDeleteAnnouncement
//	adminSetRedeemCodeEnabled / adminUpdateRedeemCode
//
// `int` 在 32 位平台上只有 32 位，于是 id=2^31 会截断成 **-2147483648**
// （或其它值），service 拿到的是另一个数：轻则 404，重则命中别的记录。
// 64 位平台不截断，但同一份请求不该因部署架构不同而语义不同。
//
// # 判据
//
// 越界 id 必须是 **400（输入非法）**，而不是「查不到 → 404」。
// 404 把「你给的 id 根本不合法」说成「这条记录不存在」，
// 运营会以为记录被删了，而不是自己拼错了 id。
// 本机是 64 位，窄化不自然触发，所以判据放在「入口是否拒绝」上。

import (
	"net/http"
	"testing"

	"github.com/gofiber/fiber/v3"
)

func TestE2EAdminPathIDsBeyondInt32AreRejected(t *testing.T) {
	e := newE2E(t)
	_, tok := e.newAdmin(t, "idbound")

	// math.MaxInt32 + 1：32 位 int 装不下的第一个值。
	const huge = "2147483648"

	t.Run("公告更新", func(t *testing.T) {
		st, body := e.put(t, "/api/v1/admin/announcements/"+huge, tok,
			map[string]any{"title": "x", "body": "y", "published": false})
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界公告 id 应 400，实际 %d %v", st, body)
		}
	})
	t.Run("公告删除", func(t *testing.T) {
		st, body := e.do(t, http.MethodDelete, "/api/v1/admin/announcements/"+huge, tok, nil)
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界公告 id 应 400，实际 %d %v", st, body)
		}
	})
	t.Run("兑换码启停", func(t *testing.T) {
		st, body := e.put(t, "/api/v1/admin/redeem-codes/"+huge+"/enabled", tok,
			map[string]any{"enabled": true})
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界兑换码 id 应 400，实际 %d %v", st, body)
		}
	})
	t.Run("兑换码更新", func(t *testing.T) {
		st, body := e.put(t, "/api/v1/admin/redeem-codes/"+huge, tok,
			map[string]any{"reward": map[string]int{"coin": 1}, "max_uses": 1})
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界兑换码 id 应 400，实际 %d %v", st, body)
		}
	})

	// 2026-12-21（t940 审计）：这三条路径此前仍是 Atoi/ParseInt 之后直接
	// 拿去查 int4 列，2^31 会以「pgx 无法编码成 int4」变成 500。
	t.Run("关卡波次读取", func(t *testing.T) {
		st, body := e.get(t, "/api/v1/admin/levels/"+huge+"/waves", tok)
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界关卡 id 应 400，实际 %d %v", st, body)
		}
	})
	t.Run("技能更新", func(t *testing.T) {
		st, body := e.put(t, "/api/v1/admin/skills/"+huge, tok,
			map[string]any{"name": "x"})
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界技能 id 应 400，实际 %d %v", st, body)
		}
	})
	t.Run("商品更新", func(t *testing.T) {
		st, body := e.put(t, "/api/v1/admin/shop/"+huge, tok,
			map[string]any{"limit_per_day": 1})
		if st != fiber.StatusBadRequest {
			t.Fatalf("越界商品 id 应 400，实际 %d %v", st, body)
		}
	})
}
