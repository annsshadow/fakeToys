// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"strings"
	"testing"
)

// TestAdminDashboardTodayStartsAtBusinessMidnight 钉住看板「今日」的日界。
//
// # 背景
//
// 看板几处「今日」计数写的是：
//
//	created_at >= ((now() AT TIME ZONE 'Asia/Shanghai')::date AT TIME ZONE 'Asia/Shanghai')
//
// `(now() AT TIME ZONE 'Asia/Shanghai')::date` 是 DATE；DATE 再
// `AT TIME ZONE 'Asia/Shanghai'` 时，PG 先把 DATE 转成 **timestamptz**
// （会话时区的 00:00），再折成 timestamp without time zone，
// 得到的是「08:00」而不是「00:00」。与 timestamptz 比较时这个
// 无时区时间又按会话时区解释，于是日界变成业务时区的 08:00
// （会话是 UTC 时更糟，变成 16:00）。
//
// 会话时区不是业务时区时（`DB_TIMEZONE` 可配，默认 Asia/Shanghai），
// 这个偏移更严重：会话是 UTC 时日界变成北京时间 16:00，
// 每天 00:00–16:00 的数据都不计入「今日」。
//
// # 判据
//
// 直接走 AdminDashboard 的行为：造三行用户（北京今天 01:00、今天 10:00、
// 昨天 23:00），今日新增必须恰好 +2。改前一行都算不进去
// （会话为 UTC 时，日界被推到北京时间 16:00）。
// 时间字面量在 SQL 侧显式带业务时区，不依赖 Go 的 tzdata 或会话时区。
func TestAdminDashboardTodayStartsAtBusinessMidnight(t *testing.T) {
	// 支持的部署配置：会话时区由 DB_TIMEZONE 决定。日界必须与它无关。
	t.Setenv("DB_TIMEZONE", "UTC")
	ts := openScratchService(t)
	ctx := context.Background()

	// 直接调未缓存的实现：AdminDashboard 有 30 秒整包缓存，
	// 插入后立刻再读会拿到旧值，测不到日界。
	base, err := ts.adminDashboardUncached(ctx)
	if err != nil {
		t.Fatalf("AdminDashboard（基线）失败：%v", err)
	}

	ts.exec(t, `
		INSERT INTO users (guest_token, nickname, created_at) VALUES
		  ('day-boundary-0100', '日界-今01',
		   ((now() AT TIME ZONE 'Asia/Shanghai')::date + time '01:00') AT TIME ZONE 'Asia/Shanghai'),
		  ('day-boundary-1000', '日界-今10',
		   ((now() AT TIME ZONE 'Asia/Shanghai')::date + time '10:00') AT TIME ZONE 'Asia/Shanghai'),
		  ('day-boundary-y2300', '日界-昨23',
		   (((now() AT TIME ZONE 'Asia/Shanghai')::date - 1) + time '23:00') AT TIME ZONE 'Asia/Shanghai')`)

	got, err := ts.adminDashboardUncached(ctx)
	if err != nil {
		t.Fatalf("AdminDashboard 失败：%v", err)
	}
	if want := base.Users.NewToday + 2; got.Users.NewToday != want {
		t.Fatalf("今日新增用户 = %d，应为 %d：北京 00:00–08:00 之间的行没有被算进「今日」，"+
			"说明日界跟着会话时区偏移了（应为业务时区 00:00）", got.Users.NewToday, want)
	}
}

// TestStatsDayBoundaryDoesNotDoubleConvertDate 是上面行为用例的源码侧补充：
// 看板的 4 处「今日」计数与近 14 天 DAU 都走同一个日界写法，
// 行为用例只覆盖了 users 一处，其余靠这里防回归。
//
// 错误形态有且只有两类：
//   - `::date AT TIME ZONE`：DATE 先被当成 timestamptz 再折成无时区时间；
//   - `(d AT TIME ZONE` / `(d + INTERVAL '1 day') AT TIME ZONE`：DAU 的日期边界同理。
//
// 正确写法是先把 DATE 显式转成 timestamp（当天 00:00），再 `AT TIME ZONE`。
func TestStatsDayBoundaryDoesNotDoubleConvertDate(t *testing.T) {
	code := stripGoComments(readFileInPackage(t, "stats.go"))
	bad := []string{
		"::date AT TIME ZONE",
		"(d AT TIME ZONE",
		"(d + INTERVAL '1 day') AT TIME ZONE",
	}
	for _, shape := range bad {
		if n := strings.Count(code, shape); n > 0 {
			t.Errorf("stats.go 有 %d 处 `%s`：DATE 会被当成 timestamptz 再折成无时区时间，"+
				"日界整体偏移 8 小时。改为先 `::timestamp` 再 `AT TIME ZONE`。", n, shape)
		}
	}
}
