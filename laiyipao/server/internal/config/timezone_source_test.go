// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package config

// C7：业务时区只能有一个来源。
//
// 旧实现：domain/telemetry.go 写死 time.FixedZone("Asia/Shanghai", 8h)，
// config/config.go 另写 const BusinessTimeZone = "Asia/Shanghai"。两处独立定义，
// 改一处另一处不跟着变、也不报错（埋点日界会与签到/任务/看板日界裂开）。

import (
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

func TestBusinessTimeZoneSingleSource(t *testing.T) {
	if BusinessTimeZone != domain.BusinessTimeZone {
		t.Fatalf("业务时区有两个来源：config=%q domain=%q", BusinessTimeZone, domain.BusinessTimeZone)
	}
	// 实际偏移不变：Asia/Shanghai = +08:00（无夏令时）。
	loc, err := time.LoadLocation(BusinessTimeZone)
	if err != nil {
		t.Fatalf("业务时区 %q 无法解析：%v", BusinessTimeZone, err)
	}
	_, offset := time.Date(2026, 12, 18, 12, 0, 0, 0, loc).Zone()
	if offset != 8*60*60 {
		t.Fatalf("业务时区偏移 = %d 秒，期望 +8h", offset)
	}
	// 埋点日界用的是同一时区：UTC 16:30 属于北京的次日。
	utc := time.Date(2026, 12, 14, 16, 30, 0, 0, time.UTC)
	if got := domain.TelemetryDay(utc); got.Day() != 15 {
		t.Errorf("TelemetryDay(%s) = %s，期望北京 12-15", utc, got)
	}
}
