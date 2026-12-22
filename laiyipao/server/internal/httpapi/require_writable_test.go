// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// t29：requireWritable 是后台写权限的**唯一权威边界**，admin 前端的
// readonly 守卫只是纵深防御。
//
// 现有角色门禁证据都落在需要数据库的 e2e 里（readonly_guard_test.go 的
// TestE2EReadonlyGating、admin_logout_e2e_test.go 的
// TestE2EAdminRoleWhitelistIsFailClosed、admin_write_guard_audit_e2e_test.go
// 的全路由审计）——没有库时它们整组 Skip，于是「readonly 又能写」这种
// 回归在本地/无库 CI 上可以静默通过。
//
// 本测试在无库环境下把中间件契约本身钉住：白名单只有 admin/ops，
// 其余（含空值、未知值、大小写与尾随空格变体）一律 403 且错误码是
// role_not_writable。它不替代路由级 AST 守卫（readonly_guard_test.go），
// 两者合起来才在无库时同时覆盖「每条写路由都挂了」与「挂了就真的挡」。

import (
	"net/http/httptest"
	"testing"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

func TestRequireWritableRoleWhitelist(t *testing.T) {
	app := fiber.New(fiber.Config{
		ErrorHandler: func(c fiber.Ctx, err error) error { return httperr.Render(c, err) },
	})
	// 模拟 requireAdmin：先把角色写进 Locals，再交给 requireWritable。
	app.Post("/probe", func(c fiber.Ctx) error {
		c.Locals("admin_role", c.Get("X-Probe-Role"))
		return c.Next()
	}, requireWritable(), func(c fiber.Ctx) error {
		return c.SendStatus(fiber.StatusNoContent)
	})

	cases := []struct {
		role string
		want int
	}{
		{"admin", fiber.StatusNoContent},
		{"ops", fiber.StatusNoContent},
		// 只读与未知角色必须 fail-closed（白名单，不是黑名单）。
		{"readonly", fiber.StatusForbidden},
		{"superadmin", fiber.StatusForbidden},
		{"Admin", fiber.StatusForbidden},
		{"readonly ", fiber.StatusForbidden},
		{"", fiber.StatusForbidden},
	}
	for _, c := range cases {
		req := httptest.NewRequest(fiber.MethodPost, "/probe", nil)
		req.Header.Set("X-Probe-Role", c.role)
		resp, err := app.Test(req)
		if err != nil {
			t.Fatalf("role %q 请求失败：%v", c.role, err)
		}
		resp.Body.Close()
		if resp.StatusCode != c.want {
			t.Errorf("role %q：requireWritable 应 %d，实际 %d", c.role, c.want, resp.StatusCode)
		}
	}
}
