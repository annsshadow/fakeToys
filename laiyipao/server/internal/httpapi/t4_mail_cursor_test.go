// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"context"
	"encoding/json"
	"fmt"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"
)

// #647：邮箱超过 50 封后仍可通过 cursor 翻页找到较早的未领奖励，且带全量未领计数。
func TestT4MailCursorPagination(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "t4_mail_page")
	ctx := context.Background()
	get := func(url string) map[string]any {
		req, _ := testReq("GET", url, nil)
		req.Header.Set("Authorization", "Bearer "+tok)
		resp, err := e.app.Test(req, fiber.TestConfig{Timeout: 10 * time.Second})
		if err != nil {
			t.Fatalf("请求 %s 失败: %v", url, err)
		}
		defer resp.Body.Close()
		if resp.StatusCode != fiber.StatusOK {
			t.Fatalf("GET %s 应 200，实际 %d", url, resp.StatusCode)
		}
		var body map[string]any
		if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
			t.Fatalf("解码 %s: %v", url, err)
		}
		return body
	}
	// 先触发周期邮件落库并把它们标记为已领，避免干扰未领计数。
	get("/api/v1/mail/?limit=50")
	if _, err := e.pool.Exec(ctx,
		`INSERT INTO mail_items (mailbox_id, user_id, claimed, claimed_at) SELECT id, user_id, true, now() FROM mailboxes WHERE user_id=$1 ON CONFLICT (mailbox_id, user_id) DO UPDATE SET claimed=true, claimed_at=now()`, uid); err != nil {
		t.Fatalf("清零已有邮件: %v", err)
	}
	// 55 封：最早一封未领，其余 54 封已领。
	for i := 0; i < 55; i++ {
		created := time.Now().Add(-time.Duration(55-i) * time.Minute)
		var id int64
		if err := e.pool.QueryRow(ctx,
			`INSERT INTO mailboxes (user_id, code, title, body, period, reward_json, created_at)`+
				` VALUES ($1, $2, $3, '旧奖励', 'onetime', '{}', $4) RETURNING id`,
			uid, fmt.Sprintf("t4_mail_%d", i), fmt.Sprintf("邮件 %d", i), created).Scan(&id); err != nil {
			t.Fatalf("插入第 %d 封邮件: %v", i, err)
		}
		if i > 0 {
			if _, err := e.pool.Exec(ctx,
				`INSERT INTO mail_items (mailbox_id, user_id, claimed, claimed_at) VALUES ($1, $2, true, now())`, id, uid); err != nil {
				t.Fatalf("标记已领: %v", err)
			}
		}
	}
	var totalMailboxes int
	if err := e.pool.QueryRow(ctx, `SELECT COUNT(*) FROM mailboxes WHERE user_id=$1`, uid).Scan(&totalMailboxes); err != nil {
		t.Fatalf("统计邮件总数: %v", err)
	}
	page1 := get("/api/v1/mail/?limit=50")
	if got := page1["total"]; got != float64(totalMailboxes) {
		t.Errorf("total=%v，期望 %d", got, totalMailboxes)
	}
	if got := page1["unclaimed_count"]; got != float64(1) {
		t.Errorf("unclaimed_count=%v，期望 1", got)
	}
	if page1["has_more"] != true {
		t.Errorf("has_more=%v，期望 true", page1["has_more"])
	}
	cursor, _ := page1["next_cursor"].(string)
	if cursor == "" {
		t.Fatal("next_cursor 为空，无法翻到较早邮件")
	}
	page2 := get("/api/v1/mail/?limit=50&cursor=" + cursor)
	seen := map[float64]bool{}
	for _, raw := range page1["items"].([]any) {
		item := raw.(map[string]any)
		seen[item["id"].(float64)] = true
	}
	var foundOldestUnclaimed bool
	for _, raw := range page2["items"].([]any) {
		item := raw.(map[string]any)
		id := item["id"].(float64)
		if seen[id] {
			t.Errorf("第二页出现重复邮件 id=%v", id)
		}
		if item["claimed"] == false {
			foundOldestUnclaimed = true
		}
	}
	if !foundOldestUnclaimed {
		t.Error("第二页未找到较早的未领取邮件")
	}
}
