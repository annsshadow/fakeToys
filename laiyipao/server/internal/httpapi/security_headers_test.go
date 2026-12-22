// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package httpapi

// 安全响应头的行为守卫（t990）：
//   - 基线头齐全且取值正确（frame DENY、nosniff、no-referrer、CSP 不带 unsafe-*）；
//   - /api/** 一律 Cache-Control: no-store，唯一例外 /api/v1/config（靠 ETag/304）；
//   - HSTS 只在生产下发，且不带 includeSubDomains。

import (
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/gofiber/fiber/v3"
)

func securityProbeApp() *fiber.App {
	app := fiber.New()
	app.Use(securityHeaders())
	app.Get("/api/v1/task/list", func(c fiber.Ctx) error { return c.SendString("ok") })
	app.Get("/api/v1/config", func(c fiber.Ctx) error { return c.SendString("cfg") })
	return app
}

func headerOf(t *testing.T, app *fiber.App, path string) map[string]string {
	t.Helper()
	resp, err := app.Test(httptest.NewRequest("GET", path, nil))
	if err != nil {
		t.Fatalf("请求 %s 失败：%v", path, err)
	}
	defer resp.Body.Close()
	out := map[string]string{}
	for _, h := range []string{
		"X-Frame-Options", "X-Content-Type-Options", "Referrer-Policy",
		"Content-Security-Policy", "Permissions-Policy", "Cache-Control",
		"Strict-Transport-Security",
	} {
		out[h] = resp.Header.Get(h)
	}
	return out
}

func TestSecurityHeadersBaseline(t *testing.T) {
	withDevMode(t, false)
	app := securityProbeApp()
	got := headerOf(t, app, "/api/v1/task/list")

	for h, want := range map[string]string{
		"X-Frame-Options":           "DENY",
		"X-Content-Type-Options":    "nosniff",
		"Referrer-Policy":           "no-referrer",
		"Cache-Control":             "no-store",
		"Strict-Transport-Security": "max-age=31536000",
	} {
		if got[h] != want {
			t.Errorf("%s = %q，期望 %q", h, got[h], want)
		}
	}
	csp := got["Content-Security-Policy"]
	if !strings.Contains(csp, "frame-ancestors 'none'") {
		t.Errorf("CSP 缺 frame-ancestors 'none'：%q", csp)
	}
	if strings.Contains(csp, "unsafe-inline") || strings.Contains(csp, "unsafe-eval") {
		t.Errorf("CSP 不得含 unsafe-*：%q", csp)
	}
	if hsts := got["Strict-Transport-Security"]; strings.Contains(hsts, "includeSubDomains") {
		t.Errorf("HSTS 不应 includeSubDomains：%q", hsts)
	}
	if got["Permissions-Policy"] == "" {
		t.Error("缺 Permissions-Policy")
	}
}

func TestSecurityHeadersConfigKeepsCacheable(t *testing.T) {
	withDevMode(t, false)
	got := headerOf(t, securityProbeApp(), "/api/v1/config")
	if got["Cache-Control"] == "no-store" {
		t.Error("/api/v1/config 不应 no-store（它靠 ETag/304）")
	}
}

func TestSecurityHeadersHstsOnlyInProduction(t *testing.T) {
	withDevMode(t, true)
	got := headerOf(t, securityProbeApp(), "/api/v1/task/list")
	if got["Strict-Transport-Security"] != "" {
		t.Errorf("dev 下不得发 HSTS：%q", got["Strict-Transport-Security"])
	}
	if got["X-Frame-Options"] != "DENY" || got["Cache-Control"] != "no-store" {
		t.Error("dev 下基线头与 no-store 仍应存在")
	}
}
