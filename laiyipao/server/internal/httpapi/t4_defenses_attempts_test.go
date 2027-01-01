// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"context"
	"encoding/json"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"
)

// #598：没有自己防线的玩家消耗挑战额度后，顶层仍须返回真实已用/剩余次数。
func TestT4DefensesTopLevelAttemptsWithoutOwnDefense(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "t4_attempts")
	if _, err := e.pool.Exec(context.Background(),
		`INSERT INTO user_daily_challenges (user_id, challenge_date, attempts, stolen_times) VALUES ($1, CURRENT_DATE, 2, 0)`, uid); err != nil {
		t.Fatalf("写入今日挑战次数: %v", err)
	}
	req, _ := testReq("GET", "/api/v1/defenses", nil)
	req.Header.Set("Authorization", "Bearer "+tok)
	resp, err := e.app.Test(req, fiber.TestConfig{Timeout: 10 * time.Second})
	if err != nil {
		t.Fatalf("请求失败: %v", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != fiber.StatusOK {
		t.Fatalf("GET /api/v1/defenses 应 200，实际 %d", resp.StatusCode)
	}
	var body map[string]any
	if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
		t.Fatalf("解码响应: %v", err)
	}
	if body["mine"] != nil {
		t.Fatalf("该玩家未布置防线，mine 应为 null，实际 %v", body["mine"])
	}
	if got := body["attempts_used_today"]; got != float64(2) {
		t.Errorf("attempts_used_today=%v，期望 2", got)
	}
	if got := body["attempts_remaining_today"]; got != float64(1) {
		t.Errorf("attempts_remaining_today=%v，期望 1", got)
	}
}
