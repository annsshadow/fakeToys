// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"testing"
	"time"
)

// TestTelemetryAllowlist 锁定 C13 的 10 事件契约与隐私白名单。
func TestTelemetryAllowlist(t *testing.T) {
	want := []string{
		"app_open", "battle_abandon", "battle_end", "battle_start", "energy_block",
		"error", "page_view", "purchase", "shop_view", "signin",
	}
	got := TelemetryEventNames()
	if len(got) != len(want) {
		t.Fatalf("事件数 %d，期望 %d: %v", len(got), len(want), got)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("事件 %d = %s，期望 %s", i, got[i], want[i])
		}
	}
}

// TestSanitizeTelemetryProps 验证服务端二次裁剪：客户端伪造的凭证键、位置、指纹一律剥掉。
func TestSanitizeTelemetryProps(t *testing.T) {
	in := map[string]string{
		"page": "stage", "guest_token": "secret", "Authorization": "Bearer x",
		"device_fingerprint": "abc", "latitude": "31.2", "nickname": "u",
		"replay_hash": "hash", "unknown": "x",
	}
	got := SanitizeTelemetryProps("page_view", in)
	if len(got) != 1 || got["page"] != "stage" {
		t.Fatalf("裁剪结果应只剩 page=stage，实际 %v", got)
	}
	long := make([]byte, 100)
	for i := range long {
		long[i] = 'a'
	}
	got = SanitizeTelemetryProps("error", map[string]string{"error_code": string(long)})
	if len(got["error_code"]) != 64 {
		t.Fatalf("值应截断到 64，实际 %d", len(got["error_code"]))
	}
}

// TestTelemetryDayIsShanghaiNotProcessTZ 锁定 DAU / 留存 / 漏斗的日界口径：
// 北京时间 00:30 必须算当天，而不是 UTC 的前一天。
func TestTelemetryDayIsShanghaiNotProcessTZ(t *testing.T) {
	ts := time.Date(2026, 12, 14, 0, 30, 0, 0, time.FixedZone("CST", 8*60*60))
	day := TelemetryDay(ts)
	if day.Year() != 2026 || day.Month() != 12 || day.Day() != 14 {
		t.Fatalf("Asia/Shanghai 00:30 应属于 12-14，实际 %v", day)
	}
	if day.Hour() != 0 || day.Minute() != 0 || day.Second() != 0 {
		t.Fatalf("日界应归一到零点，实际 %v", day)
	}
	// UTC 视角下这是 12-13 16:30——若用了 UTC 日界会错一天。
	if ts.UTC().Day() != 13 {
		t.Fatalf("测试前置：UTC 应为 13 日，实际 %v", ts.UTC())
	}
}
