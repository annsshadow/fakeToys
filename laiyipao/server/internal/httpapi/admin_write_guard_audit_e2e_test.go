// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// t37：后台权限面审计的 e2e 补缺。
//
// routes.go 的 admin 写路由**全部**挂了 requireWritable（唯一豁免 /logout
// 是会话生命周期动作），只读路由也都没误挂 —— 守卫本身没有缺口。
// 真正的缺口在测试层：readonly_guard_test.go 的 TestE2EReadonlyGating
// 用 roWrites / roReads **手写枚举**，只列了 11/19 条写路由、13/36 条读路由。
// 剩下 8 条写路由从未被「readonly→403」实测，任何一条被误改漏挂守卫，
// 静态 AST 守卫能抓、但 e2e 不会红；这正是该文件注释反复警告的反模式
// （「守卫覆盖了它写下时的那几项，而不是那个类别」）。
//
// 本文件把 e2e 从「那几项」升级到「那个类别」：从 Fiber 路由表全量枚举，
// 与 admin_auth_coverage_test.go 的同源技巧。与 AST 守卫互补 ——
// AST 证明「参数里有 requireWritable()」，这里证明「运行时真的 403」。

import (
	"fmt"
	"strings"
	"testing"

	"github.com/gofiber/fiber/v3"
)

// t37AdminWriteMethods 会改数据的 HTTP 方法（GET 刻意不在内）。
var t37AdminWriteMethods = map[string]bool{
	fiber.MethodPost: true, fiber.MethodPut: true,
	fiber.MethodPatch: true, fiber.MethodDelete: true,
}

// TestEveryAdminWriteRouteDeniesReadonly 枚举所有 admin 写路由，readonly
// 逐条打，断言全部 403；再用 admin 打其中一条（unban）证明白名单不误伤。
//
// 排除：
//   - /api/v1/admin/login：公开的后台登录端点，没有管理员身份；
//   - /api/v1/admin/logout：会话生命周期动作，readonly 可登出自己
//     （writableRouteExemptions 里带理由的唯一豁免）。
//
// 判据与静态守卫 TestEveryAdminWriteRouteRequiresWritable 严格对齐：
// 同一集合、同一豁免表，一个验结构、一个验运行时。
func TestEveryAdminWriteRouteDeniesReadonly(t *testing.T) {
	e := newE2E(t)
	_, roTok := e.newAdminRole(t, "t37_ro_write", "readonly")

	checked := 0
	for _, r := range e.app.GetRoutes() {
		if !strings.HasPrefix(r.Path, "/api/v1/admin") || !t37AdminWriteMethods[r.Method] {
			continue
		}
		// Fiber 为抽象路径 /api/v1/admin 注册各方法的 404 兜底路由；
		// 它不是一条真实端点，自然没有也不该有写守卫。
		if r.Path == "/api/v1/admin" {
			continue
		}
		if r.Path == "/api/v1/admin/login" || r.Path == "/api/v1/admin/logout" {
			continue
		}
		path := routeParamRe.ReplaceAllString(r.Path, "1")
		checked++
		// 空 body：门禁在 handler 之前。若守卫被漏挂，handler 会因非法 JSON
		// 报 400 而非 403，断言照样抓得住 —— 与 roWrites 的「参数可非法」同源。
		status, body := e.do(t, r.Method, path, roTok, nil)
		if status != fiber.StatusForbidden {
			t.Errorf("readonly %s %s 应 403（requireWritable 白名单仅 admin/ops），实际 %d %v",
				r.Method, path, status, body)
		}
	}
	// 下界保护：路由表枚举若因注册方式变化而缩水，必须报错而不是静默通过。
	if checked < 19 {
		t.Fatalf("只枚举到 %d 条需守卫的后台写路由，预期 19 —— "+
			"路由表/前缀变了？先确认再改这个下界", checked)
	}

	// 管理员写放行：白名单 admin/ops 都不该被 requireWritable 误伤。
	// unban 一个自建的临时玩家，不碰全局状态；cleanup 会清掉夹具。
	uid, _ := e.newPlayer(t, "t37_admin_writer")
	_, adminTok := e.newAdminRole(t, "t37_admin_write", "admin")
	if status, body := e.post(t,
		fmt.Sprintf("/api/v1/admin/users/%d/unban", uid), adminTok, nil); status != fiber.StatusOK {
		t.Errorf("admin 解封应 200（requireWritable 白名单含 admin），实际 %d %v", status, body)
	}
}

// TestNoAdminReadRouteRequiresWritable 枚举所有 admin GET 路由，readonly
// 逐条打，断言**不是 403** —— 只读账号应当能读；一旦某条读路由被误挂
// requireWritable，这里立刻红，且不依赖手写 roReads 列表。
//
// 判据用「非 403」而不是「必须 200」：门禁要验的只是「没被写守卫拦」。
// 参数替成 1 后，个别路由可能返回 400/404（scope 非法 / id 不存在），
// 那恰恰证明守卫没拦，属于预期。
func TestNoAdminReadRouteRequiresWritable(t *testing.T) {
	e := newE2E(t)
	_, roTok := e.newAdminRole(t, "t37_ro_read", "readonly")

	checked := 0
	for _, r := range e.app.GetRoutes() {
		if !strings.HasPrefix(r.Path, "/api/v1/admin") || r.Method != fiber.MethodGet {
			continue
		}
		if r.Path == "/api/v1/admin" { // Fiber 的抽象路径 404 兜底，非真实端点
			continue
		}
		path := routeParamRe.ReplaceAllString(r.Path, "1")
		checked++
		status, body := e.get(t, path, roTok)
		if status == fiber.StatusForbidden {
			t.Errorf("readonly 读路由 %s 不应被写守卫拦成 403，实际 %v", path, body)
		}
	}
	if checked < 30 {
		t.Fatalf("只枚举到 %d 条后台 GET 路由，预期 30+ —— 路由表/前缀变了？", checked)
	}
}
