// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"fmt"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// RetentionCohortView 是 /admin/retention 的一行。
//
// DnReady=false 表示首访日 + n 还没到（未来 cohort）：此时 Dn 恒为 0，
// 但语义是「还没发生」而不是「留存为 0」，前端必须据此区分。
type RetentionCohortView struct {
	FirstDay string `json:"firstDay"`
	Users    int64  `json:"users"`
	D1       int64  `json:"d1"`
	D7       int64  `json:"d7"`
	D1Ready  bool   `json:"d1Ready"`
	D7Ready  bool   `json:"d7Ready"`
}

// retentionCohortSQL 按首访日聚合 D1/D7。
//
// 口径（与 docs/work/laiyipao/notes/2026-12-19-003-retention-cohort-design.md 一致）：
//   - 首访日 = 用户在 [from, to) 内最早出现事件的 Asia/Shanghai 业务日；
//   - Dn = 首访日 + n 当天有至少一条事件的用户数（DISTINCT user_id 去重）；
//   - 分母 = 该首访日的用户数。
//
// # 为什么谓词写在日期表达式上
//
// 00032 建了表达式索引 idx_client_events_day ON (CAST(occurred_at AT TIME ZONE
// 'Asia/Shanghai' AS date))。对 occurred_at 直接给范围用不上它（索引键是表达式），
// 而这里按业务日过滤正是表达式谓词，可走该索引（EXPLAIN 见实现 note）。
//
// # 为什么 days 多扫 7 天
//
// D7 需要首访日 + 7 的活跃，窗口右端是 to-1 的 cohort 也要能看到 to+6，
// 所以 days 扫 [from, to+7)，而 first_seen 只在 day < to 里取 MIN。
const retentionCohortSQL = `
WITH days AS (
    SELECT DISTINCT user_id,
           (occurred_at AT TIME ZONE 'Asia/Shanghai')::date AS day
      FROM client_events
     WHERE (occurred_at AT TIME ZONE 'Asia/Shanghai')::date >= $1::date
       AND (occurred_at AT TIME ZONE 'Asia/Shanghai')::date <  ($2::date + 7)
), first_seen AS (
    SELECT user_id, MIN(day) AS first_day
      FROM days
     WHERE day < $2::date
     GROUP BY user_id
)
SELECT f.first_day,
       COUNT(*) AS users,
       COUNT(*) FILTER (
           WHERE EXISTS (SELECT 1 FROM days d WHERE d.user_id = f.user_id AND d.day = f.first_day + 1)
       ) AS d1,
       COUNT(*) FILTER (
           WHERE EXISTS (SELECT 1 FROM days d WHERE d.user_id = f.user_id AND d.day = f.first_day + 7)
       ) AS d7
  FROM first_seen f
 GROUP BY f.first_day
 ORDER BY f.first_day`

// AdminRetentionCohorts 计算 [from, to) 内首访 cohort 的 D1/D7 留存。
//
// from/to 是时间点，内部先归一到 Asia/Shanghai 业务日再传给 SQL（右端开区间）。
func (s *Service) AdminRetentionCohorts(ctx context.Context, from, to time.Time) ([]RetentionCohortView, error) {
	fromDay := domain.TelemetryDay(from).Format("2006-01-02")
	toDay := domain.TelemetryDay(to).Format("2006-01-02")

	rows, err := s.pool.Query(ctx, retentionCohortSQL, fromDay, toDay)
	if err != nil {
		return nil, fmt.Errorf("admin retention query: %w", err)
	}
	defer rows.Close()

	now := time.Now()
	out := make([]RetentionCohortView, 0, 16)
	for rows.Next() {
		var firstDay time.Time
		var users, d1, d7 int64
		if err := rows.Scan(&firstDay, &users, &d1, &d7); err != nil {
			return nil, fmt.Errorf("admin retention scan: %w", err)
		}
		_, d1Ready := domain.RetentionDay(firstDay, 1, now)
		_, d7Ready := domain.RetentionDay(firstDay, 7, now)
		// 未来 cohort 的 Dn 归 0 并置 Ready=false：SQL 的 EXISTS 对未到的日子
		// 本来就是 0，但「0」必须能被接口区分成「还没到」。
		if !d1Ready {
			d1 = 0
		}
		if !d7Ready {
			d7 = 0
		}
		out = append(out, RetentionCohortView{
			FirstDay: firstDay.Format("2006-01-02"),
			Users:    users,
			D1:       d1,
			D7:       d7,
			D1Ready:  d1Ready,
			D7Ready:  d7Ready,
		})
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("admin retention rows: %w", err)
	}
	return out, nil
}
