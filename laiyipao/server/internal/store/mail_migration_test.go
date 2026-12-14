// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package store_test

import (
	"strings"
	"testing"

	"github.com/laiyipao/server/migrations"
)

// 本地无 Postgres：只做静态守卫，证明 00033 三表 up/down 齐全且可回滚；
// 真实迁移执行由有 DB 的 E2E 覆盖，本测试不声称「已真实跑过」。
func TestMailMigrationHasUpDownAndThreeTables(t *testing.T) {
	b, err := migrations.FS.ReadFile("00033_mail_closure.sql")
	if err != nil {
		t.Fatalf("读取 00033 迁移失败: %v", err)
	}
	s := string(b)
	if !strings.Contains(s, "-- +goose Up") || !strings.Contains(s, "-- +goose Down") {
		t.Fatal("00033 必须同时包含 Up / Down 段")
	}
	for _, table := range []string{"mailboxes", "mail_items", "user_daily_state"} {
		if !strings.Contains(s, "CREATE TABLE IF NOT EXISTS "+table) {
			t.Errorf("Up 缺少 %s 幂等建表", table)
		}
		if !strings.Contains(s, "DROP TABLE IF EXISTS "+table) {
			t.Errorf("Down 缺少 %s 幂等回滚", table)
		}
	}
}
