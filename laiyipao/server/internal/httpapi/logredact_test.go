// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

// TestRedactForLog 纯逻辑单测：脱敏口径不依赖 fiber / 库。
func TestRedactForLog(t *testing.T) {
	cases := []struct {
		name, in, want string
	}{
		{"无查询串原样保留", "/api/v1/levels", "/api/v1/levels"},
		{"查询串整体丢弃-昵称", "/api/v1/admin/users?keyword=%E7%A7%98%E5%AF%86%E6%98%B5%E7%A7%B0", "/api/v1/admin/users"},
		{"查询串整体丢弃-手机号", "/api/v1/admin/users?keyword=13812345678&limit=50", "/api/v1/admin/users"},
		{"查询串整体丢弃-邮箱", "/api/v1/admin/users?keyword=a%40b.com", "/api/v1/admin/users"},
		{"fragment 也丢弃", "/api/v1/levels#section", "/api/v1/levels"},
		{"path 内手机号掩码", "/api/v1/users/13812345678/profile", "/api/v1/users/138****5678/profile"},
		{"path 内邮箱掩码", "/api/v1/admin/users/foo@example.com", "/api/v1/admin/users/***@example.com"},
		{"path 内手机号邮箱共存", "/u/13812345678/foo@example.com", "/u/138****5678/***@example.com"},
		{"短数字不误伤", "/api/v1/levels/12345", "/api/v1/levels/12345"},
		{"空串", "", ""},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			if got := redactForLog(tc.in); got != tc.want {
				t.Errorf("redactForLog(%q) = %q, want %q", tc.in, got, tc.want)
			}
		})
	}
}

// TestAccessLogDoesNotLeakQueryValues 是访问日志的守卫测试，与
// httperr/error_entry_test.go 的 TestErrorLogDoesNotLeakQueryValues 对偶：
// 前者钉住访问日志中间件，后者钉住错误日志出口，两个出口都不得泄漏查询值。
func TestAccessLogDoesNotLeakQueryValues(t *testing.T) {
	SetLogLevel("debug")
	t.Cleanup(func() { SetLogLevel("info") })
	read := captureAccessLog(t)

	app := fiber.New(fiber.Config{ErrorHandler: httperr.Render})
	app.Use(traceMiddleware())
	app.Use(requestLogger())
	app.Get("/api/v1/admin/users", func(c fiber.Ctx) error { return c.SendString("ok") })

	const nickname = "秘密昵称R973"
	req, _ := testReq("GET", "/api/v1/admin/users?keyword="+url.QueryEscape(nickname)+"&phone=13812345678", nil)
	resp, err := app.Test(req, fiber.TestConfig{Timeout: 10 * time.Second})
	if err != nil {
		t.Fatalf("请求失败：%v", err)
	}
	_ = resp.Body.Close()

	out := read()
	if !strings.Contains(out, "/api/v1/admin/users") {
		t.Errorf("访问日志应保留 path 以便定位请求：%q", out)
	}
	for _, leaked := range []string{nickname, url.QueryEscape(nickname), "13812345678", "keyword=", "phone="} {
		if strings.Contains(out, leaked) {
			t.Errorf("访问日志泄漏查询值 %q：%q", leaked, out)
		}
	}
}
