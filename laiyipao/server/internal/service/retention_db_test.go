// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

func insertClientEvent(t *testing.T, ts *testService, eventID string, userID int64, at time.Time) {
	t.Helper()
	ts.exec(t,
		`INSERT INTO client_events (event_id, user_id, event, props, occurred_at)
		 VALUES ($1, $2, 'app_open', '{}'::jsonb, $3)`,
		eventID, userID, at)
}

func cohortOf(t *testing.T, rows []RetentionCohortView, day time.Time) RetentionCohortView {
	t.Helper()
	want := day.Format("2006-01-02")
	for _, r := range rows {
		if r.FirstDay == want {
			return r
		}
	}
	t.Fatalf("没有首访日为 %s 的 cohort：%+v", want, rows)
	return RetentionCohortView{}
}

// 空数据：没有任何 client_events 时返回空列表而不是报错/空指针。
func TestAdminRetentionCohortsEmpty(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	today := domain.TelemetryDay(time.Now())
	got, err := ts.AdminRetentionCohorts(ctx, today.AddDate(0, 0, -7), today.AddDate(0, 0, 1))
	if err != nil {
		t.Fatalf("空数据不应报错：%v", err)
	}
	if len(got) != 0 {
		t.Fatalf("空数据应返回 0 行，实际 %+v", got)
	}
}

// 去重 + 跨天时区 + D1 口径：
//   - uid1 首访日 D，有两条同日重复事件 + D+1 一条 → cohort D 的 users 只算 1，D1 命中；
//   - uid2 首访日 D 只有一条，D+1 无事件 → cohort D 的 D1 不含它；
//   - uid3 的事件在 UTC 16:30（= 北京次日）→ 首访日是 D+1 而不是 D，且 D+2 有事件 → D1 命中。
func TestAdminRetentionCohortsDedupAndBusinessDay(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	d := domain.TelemetryDay(time.Now()).AddDate(0, 0, -10) // 足够久之前，D1/D7 都可判定
	at := func(day time.Time, hh, mm int) time.Time {
		return time.Date(day.Year(), day.Month(), day.Day(), hh, mm, 0, 0, businessLocation)
	}

	uid1 := ts.newUser(t, ctx)
	uid2 := ts.newUser(t, ctx)
	uid3 := ts.newUser(t, ctx)

	// uid1：同一业务日两条重复事件（去重后只算一个用户），次日再来一条。
	insertClientEvent(t, ts, "r1-a", uid1, at(d, 9, 0))
	insertClientEvent(t, ts, "r1-b", uid1, at(d, 9, 5))
	insertClientEvent(t, ts, "r1-c", uid1, at(d.AddDate(0, 0, 1), 10, 0))
	// uid2：只有首访日一条。
	insertClientEvent(t, ts, "r2-a", uid2, at(d, 12, 0))
	// uid3：UTC 16:30 落在北京次日 00:30，且次日（D+2）也有事件。
	utc := time.Date(d.Year(), d.Month(), d.Day(), 16, 30, 0, 0, time.UTC)
	insertClientEvent(t, ts, "r3-a", uid3, utc)
	insertClientEvent(t, ts, "r3-b", uid3, at(d.AddDate(0, 0, 2), 8, 0))

	got, err := ts.AdminRetentionCohorts(ctx, d, d.AddDate(0, 0, 4))
	if err != nil {
		t.Fatalf("查询失败：%v", err)
	}

	c0 := cohortOf(t, got, d)
	if c0.Users != 2 {
		t.Fatalf("cohort D 的用户数 = %d，期望 2（uid1 重复事件只算一次 + uid2）", c0.Users)
	}
	if c0.D1 != 1 {
		t.Fatalf("cohort D 的 D1 = %d，期望 1（只有 uid1 在 D+1 活跃）", c0.D1)
	}
	if !c0.D1Ready || !c0.D7Ready {
		t.Fatalf("十天前的 cohort，D1/D7 都应可判定：%+v", c0)
	}

	c1 := cohortOf(t, got, d.AddDate(0, 0, 1))
	if c1.Users != 1 {
		t.Fatalf("UTC 16:30 的事件应归到北京次日 D+1：cohort D+1 users=%d，期望 1（uid3）", c1.Users)
	}
	if c1.D1 != 1 {
		t.Fatalf("cohort D+1 的 D1 = %d，期望 1（uid3 在 D+2 活跃）", c1.D1)
	}
}

// 未来 cohort：今天首访的 cohort，D1/D7 还没发生 → Ready=false 且值为 0，
// 不能把「还没到」当成 0 留存。
func TestAdminRetentionCohortsFutureCohortNotReady(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	today := domain.TelemetryDay(time.Now())
	uid := ts.newUser(t, ctx)
	insertClientEvent(t, ts, "rf-a", uid, today.Add(12*time.Hour))

	got, err := ts.AdminRetentionCohorts(ctx, today, today.AddDate(0, 0, 1))
	if err != nil {
		t.Fatalf("查询失败：%v", err)
	}
	c := cohortOf(t, got, today)
	if c.Users != 1 || c.D1 != 0 || c.D7 != 0 {
		t.Fatalf("今天首访的 cohort 应为 users=1, D1=0, D7=0，实际 %+v", c)
	}
	if c.D1Ready || c.D7Ready {
		t.Fatalf("今天首访的 cohort，D1/D7 尚不可判定，Ready 必须为 false：%+v", c)
	}
}

// 反转/空窗口必须是 ErrBadInput（400 bad_input），不是静默空结果。
func TestAdminRetentionCohortsRejectsInvertedWindow(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	d := domain.TelemetryDay(time.Now()).AddDate(0, 0, -3)
	_, err := ts.AdminRetentionCohorts(ctx, d, d)
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("from == to 应返回 ErrBadInput，实际 %v", err)
	}
	if !strings.Contains(err.Error(), "留存窗口无效") {
		t.Fatalf("错误信息应可被精确断言（含「留存窗口无效」），实际 %v", err)
	}
}

// 超过 MaxRetentionWindowDays 的窗口必须被拒（防止 from=2000-01-01 全表扫描）。
func TestAdminRetentionCohortsRejectsOversizedWindow(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	to := domain.TelemetryDay(time.Now())
	from := to.AddDate(0, 0, -(MaxRetentionWindowDays + 1))
	_, err := ts.AdminRetentionCohorts(ctx, from, to)
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("超窗口应返回 ErrBadInput，实际 %v", err)
	}
	want := "367 天超过上限 366 天"
	if !strings.Contains(err.Error(), "留存窗口过大") || !strings.Contains(err.Error(), want) {
		t.Fatalf("错误信息应含「留存窗口过大」与 %q，实际 %v", want, err)
	}
}

// 恰好等于上限必须允许（边界不误杀）。
func TestAdminRetentionCohortsAcceptsMaxWindow(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	to := domain.TelemetryDay(time.Now())
	from := to.AddDate(0, 0, -MaxRetentionWindowDays)
	got, err := ts.AdminRetentionCohorts(ctx, from, to)
	if err != nil {
		t.Fatalf("恰好 %d 天应允许，实际 %v", MaxRetentionWindowDays, err)
	}
	if len(got) != 0 {
		t.Fatalf("空库应返回空列表，实际 %+v", got)
	}
}
