// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package store_test

import (
	"strings"
	"testing"

	"github.com/laiyipao/server/migrations"
)

// TestTelemetryMigrationHasUpAndDownForAllThreeTables 是 C13 三表迁移的
// 静态守卫：从嵌入的迁移集读出 00032，断言三表各有 CREATE IF NOT EXISTS
// 与 DROP IF EXISTS，且 Up/Down 分段齐全。
//
// ## 为什么是静态判据
//
// 迁移数守卫（domain/readme_drift_test.go）已经证明：不需要 DB 就能数
// 嵌入的迁移文件。同理，三表的 up/down **文本结构**也能脱离 DB 校验，
// 于是这条守卫在任何 CI 都能跑，而不会被「测试库没迁移」静默跳过。
//
// ## 局限（明说，不得当成通过）
//
// 这是**文本判据**：只证明 SQL 里写了 up/down，不证明在真实 PG 上
// 升降成功（有数据时的外键/索引/回滚语义）。真实往返需要
// LAIYIPAO_TEST_DATABASE_URL；本地未配置 → 未真实跑过，不声称通过。
func TestTelemetryMigrationHasUpAndDownForAllThreeTables(t *testing.T) {
	raw, err := migrations.FS.ReadFile("00032_telemetry_events.sql")
	if err != nil {
		t.Fatalf("读嵌入迁移 00032 失败：%v", err)
	}
	sql := string(raw)
	if !strings.Contains(sql, "+goose Up") {
		t.Error("00032 缺少 +goose Up")
	}
	if !strings.Contains(sql, "+goose Down") {
		t.Error("00032 缺少 +goose Down")
	}
	for _, name := range []string{"client_events", "client_events_daily", "event_cohorts"} {
		if !strings.Contains(sql, "CREATE TABLE IF NOT EXISTS "+name) {
			t.Errorf("缺少幂等建表：CREATE TABLE IF NOT EXISTS %s", name)
		}
		if !strings.Contains(sql, "DROP TABLE IF EXISTS "+name) {
			t.Errorf("缺少可回滚：DROP TABLE IF EXISTS %s", name)
		}
	}
}
