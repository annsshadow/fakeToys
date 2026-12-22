// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

// 赛季框架测试（t369）：
//   - 纯函数：seasonWindow 的业务日边界、taskPeriodStart 的 scope 分派；
//   - 带库：迁移 up/down、唯一索引、/config 的 SeasonInfo 与版本哈希、
//     scope=season 的过滤/空列表、bumpTasks 写赛季首日、重复领取、后台 round-trip。

import (
	"context"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
)

// withSeasonEnabled 在测试期间把应用开关打开（Config 快照是原子指针，测试内无并发）。
func withSeasonEnabled(t *testing.T, ts *testService) {
	t.Helper()
	old := ts.cfg.Load()
	cfg := *old
	cfg.SeasonEnabled = true
	ts.cfg.Store(&cfg)
	t.Cleanup(func() { ts.cfg.Store(old) })
}

func seasonTestDay(y int, m time.Month, d int) time.Time {
	return time.Date(y, m, d, 0, 0, 0, 0, businessLocation)
}

func TestSeasonWindowBoundaries(t *testing.T) {
	seasons := []Season{{
		ID: 7, Code: "s1", Name: "第一赛季",
		StartsOn: seasonTestDay(2026, 1, 1), EndsOn: seasonTestDay(2026, 1, 31),
		Enabled: true,
	}}
	cases := []struct {
		name string
		now  time.Time
		want bool
	}{
		{"开始前 1 秒", seasonTestDay(2026, 1, 1).Add(-time.Second), false},
		{"开始当天 00:00", seasonTestDay(2026, 1, 1), true},
		{"结束当天 23:59:59", seasonTestDay(2026, 1, 31).Add(24*time.Hour - time.Second), true},
		{"结束次日 00:00", seasonTestDay(2026, 2, 1), false},
		// UTC 2026-01-31 15:30 = 北京 23:30 ⇒ 仍属；16:30 = 北京 02-01 00:30 ⇒ 不属。
		{"UTC 北京 01-31 23:30", time.Date(2026, 1, 31, 15, 30, 0, 0, time.UTC), true},
		{"UTC 北京 02-01 00:30", time.Date(2026, 1, 31, 16, 30, 0, 0, time.UTC), false},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			season, ok := seasonWindow(c.now, seasons)
			if ok != c.want {
				t.Fatalf("seasonWindow(%v) = %v，期望 %v", c.now, ok, c.want)
			}
			if ok && season.ID != 7 {
				t.Fatalf("命中的赛季 id = %d，期望 7", season.ID)
			}
		})
	}
	if _, ok := seasonWindow(seasonTestDay(2026, 3, 1), nil); ok {
		t.Fatal("空赛季表不应命中")
	}
}

func TestTaskPeriodStartSeason(t *testing.T) {
	now := time.Date(2026, 3, 10, 15, 30, 0, 0, time.UTC)
	season := &Season{ID: 1, StartsOn: seasonTestDay(2026, 2, 1), EndsOn: seasonTestDay(2026, 2, 28)}
	got, ok := taskPeriodStart(now, "season", season)
	if !ok || !got.Equal(seasonTestDay(2026, 2, 1)) {
		t.Fatalf("赛季任务起点 = (%v, %v)，期望赛季首日", got, ok)
	}
	if _, ok := taskPeriodStart(now, "season", nil); ok {
		t.Fatal("无启用赛季时 ok 必须为 false")
	}
	for _, scope := range []string{"daily", "weekly", "achievement"} {
		got, ok := taskPeriodStart(now, scope, nil)
		if !ok || !got.Equal(periodStart(now, scope)) {
			t.Fatalf("scope=%s 的 taskPeriodStart 必须与原 periodStart 一致", scope)
		}
	}
}

// seedSeason 清空并插入一个启用赛季（id 固定，便于断言）。
func clearSeasons(t *testing.T, ts *testService) {
	t.Helper()
	// tasks.season_id 有 FK：先解开引用再删赛季。
	ts.exec(t, `UPDATE tasks SET season_id = NULL WHERE season_id IS NOT NULL`)
	ts.exec(t, `DELETE FROM tasks WHERE id >= 9000`)
	ts.exec(t, `DELETE FROM seasons`)
}

func seedSeason(t *testing.T, ts *testService, id int64, code string) {
	t.Helper()
	clearSeasons(t, ts)
	ts.exec(t, `INSERT INTO seasons (id, code, name, starts_on, ends_on, enabled)
		VALUES ($1, $2, '测试赛季', CURRENT_DATE, CURRENT_DATE + 9, true)`, id, code)
	ts.seasonCache.flush()
	ts.configMemo.mu.Lock()
	ts.configMemo.valid = false
	ts.configMemo.mu.Unlock()
}

func TestSeasonsFromDBAndConfigSwitch(t *testing.T) {
	ts := openTestService(t)
	withSeasonEnabled(t, ts)
	seedSeason(t, ts, 9001, "db-s1")
	ctx := context.Background()

	season, err := ts.CurrentSeason(ctx)
	if err != nil {
		t.Fatalf("CurrentSeason: %v", err)
	}
	if season == nil || season.Code != "db-s1" {
		t.Fatalf("CurrentSeason = %+v，期望 db-s1", season)
	}

	// 应用开关关掉：不查库、什么都不下发。
	cfg := *ts.cfg.Load()
	cfg.SeasonEnabled = false
	ts.cfg.Store(&cfg)
	seasons, err := ts.Seasons(ctx)
	if err != nil || seasons != nil {
		t.Fatalf("开关关闭时 Seasons = (%v, %v)，期望 (nil, nil)", seasons, err)
	}
}

func TestSeasonTaskLoadBumpClaim(t *testing.T) {
	ts := openTestService(t)
	withSeasonEnabled(t, ts)
	seedSeason(t, ts, 9001, "life")
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	ts.exec(t, `INSERT INTO tasks (id, code, name, scope, target, metric, reward, enabled, season_id)
		VALUES (9001, 'season_kill', '赛季击杀', 'season', 1, 'kills', '{"coin": 1}', true, 9001)`)
	ts.tasksCache.flush()

	views, err := ts.LoadTasks(ctx, uid, "season")
	if err != nil {
		t.Fatalf("LoadTasks: %v", err)
	}
	if len(views) != 1 || views[0].ID != 9001 {
		t.Fatalf("scope=season 应返回 1 条赛季任务，实得 %+v", views)
	}

	// 进度累加到赛季首日那一行。
	if err := ts.DB.Tx(ctx, func(tx pgx.Tx) error {
		return ts.bumpTasks(ctx, tx, uid, map[string]int64{"kills": 1}, time.Now())
	}); err != nil {
		t.Fatalf("bumpTasks: %v", err)
	}
	var taskDate time.Time
	if err := ts.pool.QueryRow(ctx,
		`SELECT task_date FROM user_tasks WHERE user_id = $1 AND task_id = 9001`,
		uid).Scan(&taskDate); err != nil {
		t.Fatalf("读 user_tasks: %v", err)
	}
	// DATE 列读回来是 UTC 零点，与业务时区的同一个自然日不是同一 instant，
	// 按日期字符串比较（口径是「哪一天」）。
	if taskDate.Format("2006-01-02") != seasonDay(time.Now()).Format("2006-01-02") {
		t.Fatalf("task_date = %v，期望赛季首日", taskDate)
	}

	// 领取一次成功，第二次必须失败（不重复发奖）。
	if _, err := ts.ClaimTask(ctx, uid, 9001); err != nil {
		t.Fatalf("首次领取: %v", err)
	}
	if _, err := ts.ClaimTask(ctx, uid, 9001); err == nil {
		t.Fatal("重复领取必须失败")
	}

	// 赛季停用后：空数组（不是 nil、不是错误）。
	ts.exec(t, `UPDATE seasons SET enabled = false WHERE id = 9001`)
	ts.seasonCache.flush()
	views, err = ts.LoadTasks(ctx, uid, "season")
	if err != nil {
		t.Fatalf("停用后 LoadTasks: %v", err)
	}
	if views == nil || len(views) != 0 {
		t.Fatalf("停用后应返回空数组，实得 %+v", views)
	}
}

func TestGameConfigSeasonAndVersion(t *testing.T) {
	ts := openTestService(t)
	withSeasonEnabled(t, ts)
	seedSeason(t, ts, 9001, "cfg-s")
	ctx := context.Background()

	cfg := ts.gameConfig(ctx)
	if cfg.Season == nil || cfg.Season.Code != "cfg-s" {
		t.Fatalf("gameConfig 未包含赛季：%+v", cfg.Season)
	}
	first := cfg.Version

	ts.exec(t, `UPDATE seasons SET name = '改名' WHERE id = 9001`)
	ts.seasonCache.flush()
	cfg = ts.gameConfig(ctx)
	if cfg.Season == nil || cfg.Season.Name != "改名" {
		t.Fatalf("改名后 gameConfig 未刷新：%+v", cfg.Season)
	}
	if cfg.Version == first {
		t.Fatal("赛季变化后 /config 版本哈希必须变化（否则客户端永远 304）")
	}
}

func TestAdminSeasonRoundTrip(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	clearSeasons(t, ts)
	ts.exec(t, `INSERT INTO seasons (id, code, name, starts_on, ends_on, enabled)
		VALUES (9101, 'adm', '后台', CURRENT_DATE, CURRENT_DATE + 1, false),
		       (9102, 'adm2', '后台2', CURRENT_DATE, CURRENT_DATE + 1, false)`)

	items, err := ts.AdminSeasons(ctx)
	if err != nil || len(items) < 2 {
		t.Fatalf("AdminSeasons = (%d, %v)，期望至少 2 条", len(items), err)
	}
	enabled := true
	// admin_audit_logs.admin_id 有 FK：先造一个后台账号。
	ts.exec(t, `INSERT INTO admin_users (id, username, password_hash, role)
		VALUES (9001, 'season-admin', 'x', 'admin') ON CONFLICT (id) DO NOTHING`)
	season, err := ts.AdminUpdateSeason(ctx, 9101, &enabled, nil, nil,
		AdminAuditCtx{AdminID: 9001, IP: "127.0.0.1"})
	if err != nil || !season.Enabled {
		t.Fatalf("启用失败：%+v, %v", season, err)
	}
	// 后台写必须留审计（audit_coverage_guard_test 的结构判据之外的行为验证）。
	var audits int
	if err := ts.pool.QueryRow(ctx, `SELECT count(*) FROM admin_audit_logs
		WHERE action = 'update_season' AND target = '9101'`).Scan(&audits); err != nil {
		t.Fatalf("读审计: %v", err)
	}
	if audits == 0 {
		t.Fatal("赛季更新没有写审计记录")
	}
	// 第二个赛季再启用 → 唯一部分索引 → 可读的 ErrBadInput（不是 500）。
	if _, err := ts.AdminUpdateSeason(ctx, 9102, &enabled, nil, nil); !errors.Is(err, ErrBadInput) {
		t.Fatalf("同时启用两个赛季应返回 ErrBadInput，实得 %v", err)
	}
	// 窗口倒挂 → CHECK → ErrBadInput。
	before := seasonTestDay(2020, 1, 1)
	// ends_on 早于 starts_on → CHECK 违反 → 可读的 ErrBadInput（不是 500）。
	if _, err := ts.AdminUpdateSeason(ctx, 9101, nil, nil, &before); !errors.Is(err, ErrBadInput) {
		t.Fatalf("窗口倒挂应返回 ErrBadInput，实得 %v", err)
	}
	if _, err := ts.AdminUpdateSeason(ctx, 999999, &enabled, nil, nil); !errors.Is(err, ErrNotFound) {
		t.Fatalf("不存在的赛季应返回 ErrNotFound，实得 %v", err)
	}
}

// splitMigrationStatements 把迁移 SQL 段按 ';' 切开（本迁移没有带分号的字符串字面量）。
func splitMigrationStatements(section string) []string {
	var out []string
	for _, stmt := range strings.Split(section, ";") {
		stmt = strings.TrimSpace(stmt)
		if stmt == "" || migrationOnlyComments(stmt) {
			continue
		}
		out = append(out, stmt)
	}
	return out
}

func migrationOnlyComments(stmt string) bool {
	for _, line := range strings.Split(stmt, "\n") {
		line = strings.TrimSpace(line)
		if line != "" && !strings.HasPrefix(line, "--") {
			return false
		}
	}
	return true
}

func TestSeasonMigrationUpDown(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	raw, err := os.ReadFile(filepath.Join("..", "..", "migrations", "00041_season_framework.sql"))
	if err != nil {
		t.Fatalf("读迁移文件: %v", err)
	}
	text := string(raw)
	upStart := strings.Index(text, "-- +goose Up")
	downStart := strings.Index(text, "-- +goose Down")
	if upStart < 0 || downStart < 0 {
		t.Fatalf("迁移文件缺少 goose 注解")
	}
	up := text[upStart+len("-- +goose Up") : downStart]
	down := text[downStart+len("-- +goose Down"):]

	upCount := func() int {
		var n int
		if err := ts.pool.QueryRow(ctx, `SELECT count(*) FROM information_schema.columns
			WHERE table_name = 'tasks' AND column_name = 'season_id'`).Scan(&n); err != nil {
			t.Fatalf("查列: %v", err)
		}
		return n
	}
	if upCount() != 1 {
		t.Fatal("迁移后 tasks.season_id 应存在")
	}
	// 唯一部分索引：两条 enabled 必须被拒。
	ts.exec(t, `INSERT INTO seasons (id, code, name, starts_on, ends_on, enabled)
		VALUES (9201, 'u1', 'u1', CURRENT_DATE, CURRENT_DATE, true)`)
	if _, err := ts.pool.Exec(ctx, `INSERT INTO seasons (id, code, name, starts_on, ends_on, enabled)
		VALUES (9202, 'u2', 'u2', CURRENT_DATE, CURRENT_DATE, true)`); err == nil {
		t.Fatal("同时存在两个 enabled 赛季必须被唯一索引拒绝")
	}

	for _, stmt := range splitMigrationStatements(down) {
		ts.exec(t, stmt)
	}
	if upCount() != 0 {
		t.Fatal("Down 后 tasks.season_id 应消失")
	}
	var tables int
	if err := ts.pool.QueryRow(ctx,
		`SELECT count(*) FROM information_schema.tables WHERE table_name = 'seasons'`).Scan(&tables); err != nil {
		t.Fatalf("查表: %v", err)
	}
	if tables != 0 {
		t.Fatal("Down 后 seasons 表应消失")
	}
	for _, stmt := range splitMigrationStatements(up) {
		ts.exec(t, stmt)
	}
	if upCount() != 1 {
		t.Fatal("重新 Up 后 tasks.season_id 应恢复")
	}
}
