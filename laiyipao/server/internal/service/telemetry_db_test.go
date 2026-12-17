// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

func telemetryEvent(id, name string, props map[string]string) IncomingTelemetryEvent {
	return IncomingTelemetryEvent{
		EventID:    id,
		Event:      name,
		OccurredAt: time.Now().UnixMilli(),
		Props:      props,
	}
}

func assertDaily(t *testing.T, ts *testService, event, page, level string, wantCount, wantDau int64) {
	t.Helper()
	var count, dau int64
	err := ts.db.Pool.QueryRow(context.Background(),
		`SELECT event_count, dau_count FROM client_events_daily
		 WHERE day = $1::date AND event = $2 AND page = $3 AND level_id = $4 AND user_bucket = ''`,
		domain.TelemetryDay(time.Now()).Format("2006-01-02"), event, page, level).Scan(&count, &dau)
	if err != nil {
		t.Fatalf("读日汇总 %s/%s/%s 失败：%v", event, page, level, err)
	}
	if count != wantCount || dau != wantDau {
		t.Fatalf("日汇总 %s/%s/%s = (event_count %d, dau %d)，期望 (%d, %d)",
			event, page, level, count, dau, wantCount, wantDau)
	}
}

// R665：埋点改 pgx.Batch 一次往返后，逐条执行的顺序语义必须不变：
// DAU 只在「该用户当天同维度首次出现」时 +1，同一批里的第二条不能重复计。
func TestIngestEventsBatchesWithoutChangingDau(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	n, err := ts.IngestEvents(ctx, uid, []IncomingTelemetryEvent{
		telemetryEvent("ev-a", "page_view", map[string]string{"page": "/home"}),
		telemetryEvent("ev-b", "page_view", map[string]string{"page": "/home"}),
		telemetryEvent("ev-c", "app_open", nil),
	})
	if err != nil || n != 3 {
		t.Fatalf("首批应写入 3 条，实际 (%d, %v)", n, err)
	}
	assertDaily(t, ts, "page_view", "/home", "", 2, 1)
	assertDaily(t, ts, "app_open", "", "", 1, 1)

	// 重复 event_id 幂等：明细与日汇总都不重复计。
	// （此前汇总无条件 +1，客户端超时重发同一批会把 event_count 抬高。）
	n, err = ts.IngestEvents(ctx, uid, []IncomingTelemetryEvent{
		telemetryEvent("ev-a", "page_view", map[string]string{"page": "/home"}),
		telemetryEvent("ev-d", "battle_end", map[string]string{"level_id": "3"}),
	})
	if err != nil || n != 1 {
		t.Fatalf("重复 event_id 只应新增 1 条，实际 (%d, %v)", n, err)
	}
	assertDaily(t, ts, "page_view", "/home", "", 2, 1)
	assertDaily(t, ts, "battle_end", "", "3", 1, 1)

	// 顺序敏感：已有日汇总行时，新用户同一批的两条事件只允许把 DAU 加 1。
	// 若先把明细全部插入再做汇总，第一条的 EXISTS 会看见同批第二条 → DAU 不增。
	uid2 := ts.newUser(t, ctx)
	if _, err := ts.db.Pool.Exec(ctx,
		`INSERT INTO client_events_daily (day, event, page, level_id, user_bucket, event_count, dau_count)
		 VALUES ($1::date, 'shop_view', '', '', '', 10, 5)`,
		domain.TelemetryDay(time.Now()).Format("2006-01-02")); err != nil {
		t.Fatalf("预置日汇总失败：%v", err)
	}
	n, err = ts.IngestEvents(ctx, uid2, []IncomingTelemetryEvent{
		telemetryEvent("ev-e", "shop_view", nil),
		telemetryEvent("ev-f", "shop_view", nil),
	})
	if err != nil || n != 2 {
		t.Fatalf("新用户两条应写入 2 条，实际 (%d, %v)", n, err)
	}
	assertDaily(t, ts, "shop_view", "", "", 12, 6)
}

// dailyOf 读某天某维度的日汇总（不存在时 ok=false）。
func dailyOf(t *testing.T, ts *testService, day, event string) (count, dau int64, ok bool) {
	t.Helper()
	err := ts.db.Pool.QueryRow(context.Background(),
		`SELECT event_count, dau_count FROM client_events_daily
		 WHERE day = $1::date AND event = $2 AND page = '' AND level_id = '' AND user_bucket = ''`,
		day, event).Scan(&count, &dau)
	if err != nil {
		return 0, 0, false
	}
	return count, dau, true
}

// F4（t129 复核）：迟到超过明细保留期的事件不得再累加日汇总。
//
// DAU 去重靠明细里 EXISTS 同一天同用户的事件；那天的明细被 prune 清掉之后，
// 一条补发的老事件会被当成「当天首次出现」，把 dau_count 再加一次，
// 甚至凭空重建一个已清理的日桶。
func TestIngestEventsLateEventDoesNotReincrementDau(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	old := time.Now().AddDate(0, 0, -100) // 早于 90 天保留期
	day := domain.TelemetryDay(old).Format("2006-01-02")
	ts.exec(t, `INSERT INTO client_events_daily (day, event, page, level_id, user_bucket, event_count, dau_count)
	            VALUES ($1::date, 'page_view', '', '', '', 5, 1)`, day)

	n, err := ts.IngestEvents(ctx, uid, []IncomingTelemetryEvent{{
		EventID: "late-old", Event: "page_view", OccurredAt: old.UnixMilli(),
	}})
	if err != nil || n != 1 {
		t.Fatalf("迟到事件应写入明细 (1, nil)，实际 (%d, %v)", n, err)
	}
	count, dau, ok := dailyOf(t, ts, day, "page_view")
	if !ok || count != 5 || dau != 1 {
		t.Fatalf("日汇总不应被迟到事件改动，实际 (count=%d, dau=%d, ok=%v)，期望 (5, 1, true)", count, dau, ok)
	}
	// 明细保留真实时间：它是证据，不被篡改。
	var occurred time.Time
	if err := ts.db.Pool.QueryRow(ctx,
		`SELECT occurred_at FROM client_events WHERE event_id = 'late-old'`).Scan(&occurred); err != nil {
		t.Fatalf("读明细失败：%v", err)
	}
	if d := occurred.Sub(old); d > time.Minute || d < -time.Minute {
		t.Errorf("明细应保留客户端上报的时间 %s，实际 %s", old, occurred)
	}
}

// F4 的反面：保留期内的事件（哪怕跨了午夜）仍按它自己的业务日累加。
func TestIngestEventsWithinRetentionStillAggregates(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	at := time.Now().Add(-48 * time.Hour)
	day := domain.TelemetryDay(at).Format("2006-01-02")
	if _, err := ts.IngestEvents(ctx, uid, []IncomingTelemetryEvent{{
		EventID: "recent-late", Event: "page_view", OccurredAt: at.UnixMilli(),
	}}); err != nil {
		t.Fatalf("上报失败：%v", err)
	}
	count, dau, ok := dailyOf(t, ts, day, "page_view")
	if !ok || count != 1 || dau != 1 {
		t.Fatalf("两天前的事件应落进它自己的业务日 (1, 1)，实际 (count=%d, dau=%d, ok=%v)", count, dau, ok)
	}
}

// F4（时钟超前）：未来时间戳按服务端当前时间记，不造出「未来」日桶。
func TestIngestEventsFutureTimestampIsClamped(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	future := time.Now().Add(48 * time.Hour)
	if _, err := ts.IngestEvents(ctx, uid, []IncomingTelemetryEvent{{
		EventID: "future-clock", Event: "app_open", OccurredAt: future.UnixMilli(),
	}}); err != nil {
		t.Fatalf("上报失败：%v", err)
	}
	var occurred time.Time
	if err := ts.db.Pool.QueryRow(ctx,
		`SELECT occurred_at FROM client_events WHERE event_id = 'future-clock'`).Scan(&occurred); err != nil {
		t.Fatalf("读明细失败：%v", err)
	}
	if occurred.After(time.Now().Add(time.Minute)) {
		t.Errorf("未来时间戳应被夹到当前时间，实际 %s", occurred)
	}
	if _, _, ok := dailyOf(t, ts, domain.TelemetryDay(future).Format("2006-01-02"), "app_open"); ok {
		t.Error("不应为未来那天建日汇总")
	}
}
