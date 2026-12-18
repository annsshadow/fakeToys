// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"testing"
	"time"
)

// 跨天时区：UTC 16:30 已经是北京次日 00:30，cohort 日界必须用业务时区，
// 不能用 UTC 或进程本地时区。
func TestRetentionDayUsesBusinessTimeZone(t *testing.T) {
	utc := time.Date(2026, 12, 18, 16, 30, 0, 0, time.UTC)
	if got, want := TelemetryDay(utc).Format("2006-01-02"), "2026-12-19"; got != want {
		t.Fatalf("UTC 16:30 应归到北京次日 %s，实际 %s", want, got)
	}
	day, ready := RetentionDay(utc, 1, time.Date(2026, 12, 20, 10, 0, 0, 0, time.UTC))
	if !ready {
		t.Fatal("首访日为 12-19、today 为 12-20，D1（12-20）应可判定")
	}
	if got, want := day.Format("2006-01-02"), "2026-12-20"; got != want {
		t.Fatalf("D1 日期 = %s，期望 %s", got, want)
	}
}

// 未来 cohort：首访日 + n 还没到，必须 Ready=false，不能当成 0 留存。
func TestRetentionDayFutureCohortIsNotReady(t *testing.T) {
	today := time.Date(2026, 12, 18, 9, 0, 0, 0, time.UTC) // 北京 17:00，业务日 12-18
	firstDay := TelemetryDay(today)                        // 今天首访
	if _, ready := RetentionDay(firstDay, 1, today); ready {
		t.Fatal("今天首访的 cohort，D1 还没发生，不应可判定")
	}
	if _, ready := RetentionDay(firstDay, 7, today); ready {
		t.Fatal("今天首访的 cohort，D7 还没发生，不应可判定")
	}
	// 昨天首访：D1（今天）刚好可判定，D7 仍不可。
	if _, ready := RetentionDay(firstDay.AddDate(0, 0, -1), 1, today); !ready {
		t.Fatal("昨天首访的 cohort，D1 应可判定")
	}
	if _, ready := RetentionDay(firstDay.AddDate(0, 0, -1), 7, today); ready {
		t.Fatal("昨天首访的 cohort，D7 不应可判定")
	}
}

// 边界：firstDay 传入带时分秒的时间也必须先归一到业务日零点。
func TestRetentionDayNormalizesFirstDay(t *testing.T) {
	first := time.Date(2026, 12, 18, 23, 59, 0, 0, time.UTC) // 北京 12-19 07:59
	today := time.Date(2026, 12, 20, 1, 0, 0, 0, time.UTC)   // 北京 12-20 09:00
	day, ready := RetentionDay(first, 1, today)
	if !ready {
		t.Fatal("首访日归一为 12-19，D1=12-20 应可判定")
	}
	if got, want := day.Format("2006-01-02"), "2026-12-20"; got != want {
		t.Fatalf("D1 日期 = %s，期望 %s", got, want)
	}
}
