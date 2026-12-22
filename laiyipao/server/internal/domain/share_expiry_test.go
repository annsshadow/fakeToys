// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"testing"
	"time"
)

// TestShareCodeExpiredBoundary 表驱动钉住过期口径（t517）：
//   - ttl<=0 关闭过期（兼容旧码/测试档）；
//   - 以 Asia/Shanghai 业务日算天数差，满 ttl 天即过期；
//   - 畸形 business_day fail-loud（返回 error，调用方按无效码处理）。
//
// 时钟完全由入参 now 注入，边界可证伪、不依赖真实时间。
func TestShareCodeExpiredBoundary(t *testing.T) {
	noon := func(day string) time.Time {
		ts, err := time.ParseInLocation("2006-01-02 15:04", day+" 12:00", telemetryLocation)
		if err != nil {
			t.Fatal(err)
		}
		return ts
	}
	cases := []struct {
		name    string
		day     string
		now     time.Time
		ttl     int
		want    bool
		wantErr bool
	}{
		{"ttl关闭-旧码不过期", "2026-01-01", noon("2026-12-19"), 0, false, false},
		{"ttl负数-关闭", "2026-01-01", noon("2026-12-19"), -1, false, false},
		{"当天-未过期", "2026-12-19", noon("2026-12-19"), 30, false, false},
		{"第29天-未过期", "2026-11-20", noon("2026-12-19"), 30, false, false},
		{"第30天-满期即过期", "2026-11-19", noon("2026-12-19"), 30, true, false},
		{"第31天-过期", "2026-11-18", noon("2026-12-19"), 30, true, false},
		{"未来业务日-未过期", "2026-12-20", noon("2026-12-19"), 30, false, false},
		{"畸形业务日-fail-loud", "not-a-date", noon("2026-12-19"), 30, false, true},
		{"空业务日-fail-loud", "", noon("2026-12-19"), 30, false, true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			got, err := ShareCodeExpired(tc.day, tc.now, tc.ttl)
			if (err != nil) != tc.wantErr {
				t.Fatalf("ShareCodeExpired(%q, %v, %d) err=%v，wantErr=%v", tc.day, tc.now, tc.ttl, err, tc.wantErr)
			}
			if got != tc.want {
				t.Fatalf("ShareCodeExpired(%q, %v, %d)=%v，期望 %v", tc.day, tc.now, tc.ttl, got, tc.want)
			}
		})
	}
}

// TestShareCodeExpiredTimezone 跨天时区：UTC 16:30 = 北京次日，过期判断跟业务日走。
// 若一个码生成于北京 2026-11-19，而「现在」是 UTC 2026-12-19 16:30（北京 12-20），
// 天数差按北京日 = 31 天 → 已满 30 天过期；若误用 UTC 日则差 30 天，结论相同但
// 这个用例钉住「用 TelemetryDay 归一」而不是裸 time.Now().Day()。
func TestShareCodeExpiredTimezone(t *testing.T) {
	utc1630 := time.Date(2026, 12, 19, 16, 30, 0, 0, time.UTC) // 北京 12-20
	got, err := ShareCodeExpired("2026-11-19", utc1630, 30)
	if err != nil {
		t.Fatal(err)
	}
	if !got {
		t.Fatal("北京 12-20 看 11-19 的码，满 30 天应过期（业务日归一）")
	}
}
