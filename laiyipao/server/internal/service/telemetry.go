// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"encoding/json"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/laiyipao/server/internal/domain"
)

// TelemetryBatchMaxEvents 是单次上报的事件上限（与客户端 MAX_BATCH 对齐）。
const TelemetryBatchMaxEvents = 50

// IncomingTelemetryEvent 是批量上报的单个事件条目。
// user_id **不接受客户端传入**，只从已认证令牌解析，防止冒填他人身份。
type IncomingTelemetryEvent struct {
	EventID    string            `json:"event_id"`
	Event      string            `json:"event"`
	OccurredAt int64             `json:"ts"`
	Props      map[string]string `json:"props"`
}

// IngestEvents 批量落埋点：二次裁剪 → event_id 幂等去重 → 写入明细，
// 同事务更新 Asia/Shanghai 日汇总。用户身份由调用方（已认证）传入。
func (s *Service) IngestEvents(ctx context.Context, userID int64, in []IncomingTelemetryEvent) (int, error) {
	if len(in) == 0 {
		return 0, nil
	}
	if len(in) > TelemetryBatchMaxEvents {
		return 0, fmt.Errorf("%w: 单批最多 %d 条", ErrBadInput, TelemetryBatchMaxEvents)
	}
	loc := businessLocation
	now := time.Now().In(loc)
	type row struct {
		id    string
		ev    string
		ts    time.Time
		props []byte
		page  string
		level string
	}
	rows := make([]row, 0, len(in))
	seen := make(map[string]bool, len(in))
	for _, e := range in {
		if !domain.TelemetryEvents[e.Event] || e.EventID == "" || seen[e.EventID] {
			continue
		}
		seen[e.EventID] = true
		props := domain.SanitizeTelemetryProps(e.Event, e.Props)
		pb, err := json.Marshal(props)
		if err != nil {
			continue
		}
		occurred := time.UnixMilli(e.OccurredAt).In(loc)
		if e.OccurredAt <= 0 {
			occurred = now
		}
		rows = append(rows, row{
			id: e.EventID, ev: e.Event, ts: occurred, props: pb,
			page: props["page"], level: props["level_id"],
		})
	}
	if len(rows) == 0 {
		return 0, nil
	}

	tx, err := s.DB.Pool.Begin(ctx)
	if err != nil {
		return 0, err
	}
	defer tx.Rollback(ctx)

	// 每条事件一条语句（明细 CTE + 日汇总），用 pgx.Batch 按原顺序一次发出：
	// 服务端仍逐条执行，日汇总里的 DAU EXISTS 看到的恰好是「此前已执行」
	// 的那些行，语义与逐条执行完全一致，而往返次数从 2N 降到 N。
	batch := &pgx.Batch{}
	for _, r := range rows {
		// day/event/page/level 维度汇总；user_bucket 留空（后续留存分析再分桶）。
		// day 用 domain.TelemetryDay 归一到 Asia/Shanghai，与 SQL 侧
		// (occurred_at AT TIME ZONE 'Asia/Shanghai')::date 同一日界口径。
		day := domain.TelemetryDay(r.ts).Format("2006-01-02")
		// 明细与日汇总合成一条语句：日汇总只在 event_id **真正插入**时更新。
		// 拆成两条时明细有 ON CONFLICT DO NOTHING、汇总却无条件 +1，客户端
		// 超时重发同一批（event_id 不变）会把 event_count 反复抬高。
		// dau_count 只在该用户当天、同维度下**首次**出现时 +1。
		// 排除刚插入的这条 event_id（否则永远命中自己），并按 page/level
		// 维度对齐——每行的 DAU 是该维度下的去重人数。
		batch.Queue(`
			WITH ins AS (
			  INSERT INTO client_events (event_id, user_id, event, props, occurred_at)
			  VALUES ($1, $2, $3, $4::jsonb, $5)
			  ON CONFLICT (event_id) DO NOTHING
			  RETURNING event_id
			)
			INSERT INTO client_events_daily (day, event, page, level_id, user_bucket, event_count, dau_count)
			SELECT $6::date, $3, $7, $8, '', 1, 1 FROM ins
			ON CONFLICT (day, event, page, level_id, user_bucket) DO UPDATE SET
			  event_count = client_events_daily.event_count + 1,
			  dau_count = client_events_daily.dau_count + (
			    SELECT CASE WHEN EXISTS (
			      SELECT 1 FROM client_events ce
			      WHERE ce.event = $3
			        AND (ce.occurred_at AT TIME ZONE 'Asia/Shanghai')::date = $6::date
			        AND ce.user_id = $2
			        AND ce.event_id <> $1
			        AND ($7 = '' OR ce.props->>'page' = $7)
			        AND ($8 = '' OR ce.props->>'level_id' = $8)
			    ) THEN 0 ELSE 1 END)`,
			r.id, userID, r.ev, string(r.props), r.ts, day, r.page, r.level)
	}
	br := tx.SendBatch(ctx, batch)
	inserted := 0
	for range rows {
		tag, err := br.Exec()
		if err != nil {
			br.Close()
			return 0, err
		}
		inserted += int(tag.RowsAffected())
	}
	if err := br.Close(); err != nil {
		return 0, err
	}
	if err := tx.Commit(ctx); err != nil {
		return 0, err
	}
	return inserted, nil
}
