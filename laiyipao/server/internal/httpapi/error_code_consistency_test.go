// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// t1021 审计：参数校验错误的对外码必须一致。
//
// 修前 R7/R14/R20/R21 的参数错误直接 `fiber.NewError(400, ...)`，落进
// Render 的 *fiber.Error 分支 → 对外码是 http_error；而其余所有 400 都是
// bad_input/bad_json。同一类「参数非法」两个码，客户端按码分支必漏一条。
//
// http_error 的语义是「框架错误」（未知路由/方法不允许/body 超限），
// 状态由框架给出、码不绑定单一状态 —— 参数错误不属于它。

import (
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

func TestParamValidationUsesBadInputCode(t *testing.T) {
	s := &Server{}
	cases := []struct {
		name string
		path string
		run  func(c fiber.Ctx) error
	}{
		{"levelCoach 重复 window_days", "/x?window_days=30&window_days=30", s.meLevelCoach},
		{"levelCoach 非法 window_days", "/x?window_days=7", s.meLevelCoach},
		{"meBattleEfficiency 非法 window_days", "/x?window_days=7", s.meBattleEfficiency},
		{"adminBattleEfficiency 非法 window_days", "/x?window_days=7", s.adminBattleEfficiency},
		{"adviceAction 重复 element", "/x?element=a&element=b", s.meAdviceAction},
		{"impact 重复 kind", "/x?kind=skill&kind=equipment", s.meRecommendationImpact},
		{"impact id 非整数", "/x?kind=skill&id=x&replace=1", s.meRecommendationImpact},
		{"impact 缺 replace", "/x?kind=skill&id=1", s.meRecommendationImpact},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			app := fiber.New(fiber.Config{ErrorHandler: httperr.Render})
			app.Get("/x", tc.run)
			resp, err := app.Test(httptest.NewRequest("GET", tc.path, nil),
				fiber.TestConfig{Timeout: 5 * time.Second})
			if err != nil {
				t.Fatalf("请求失败：%v", err)
			}
			defer resp.Body.Close()
			if resp.StatusCode != fiber.StatusBadRequest {
				t.Fatalf("status = %d，期望 400", resp.StatusCode)
			}
			if ct := resp.Header.Get(fiber.HeaderContentType); !strings.HasPrefix(ct, fiber.MIMEApplicationJSON) {
				t.Errorf("Content-Type = %q，期望 JSON", ct)
			}
			var body httperr.APIError
			if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
				t.Fatalf("响应不是 JSON 信封：%v", err)
			}
			if body.Error.Code != httperr.CodeBadInput {
				t.Errorf("code = %q，期望 %q（参数错误不能落进 http_error）",
					body.Error.Code, httperr.CodeBadInput)
			}
			if body.Error.Message == "" {
				t.Error("message 为空：前端无法定位是哪条参数错了")
			}
		})
	}
}

// 负锚点：http_error 仍保留给真正的框架错误（未知路由）。
// 否则「把 fiber.NewError 全换成 bad_input」可能被误修成「http_error 消失」。
func TestFrameworkErrorStillUsesHTTPErrorCode(t *testing.T) {
	app := fiber.New(fiber.Config{ErrorHandler: httperr.Render})
	app.Get("/x", func(c fiber.Ctx) error { return c.SendStatus(fiber.StatusOK) })
	resp, err := app.Test(httptest.NewRequest("GET", "/no-such-route", nil),
		fiber.TestConfig{Timeout: 5 * time.Second})
	if err != nil {
		t.Fatalf("请求失败：%v", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != fiber.StatusNotFound {
		t.Fatalf("status = %d，期望 404", resp.StatusCode)
	}
	var body httperr.APIError
	if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
		t.Fatalf("响应不是 JSON 信封：%v", err)
	}
	if body.Error.Code != httperr.CodeHTTPError {
		t.Errorf("code = %q，期望 %q", body.Error.Code, httperr.CodeHTTPError)
	}
}
