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

// MaxRetentionWindowDays 是留存查询允许的最大窗口跨度（天）。
//
// 依据：留存看板按「年」对账已经够用（366 覆盖闰年），默认只看最近 14 个业务日；
// 更大的窗口只会让表达式索引上的范围扫描无界增长（from=2000-01-01 会把全表
// 都算一遍），对看板没有额外价值。
const MaxRetentionWindowDays = 366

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
//
// 窗口校验（放在服务层而不是只靠 handler 的 queryTimeRange，保证任何调用方都受约束）：
//   - from 不早于 to → ErrBadInput；
//   - 跨度超过 MaxRetentionWindowDays → ErrBadInput。
//
// 两者都经 httperr 映射成 400 bad_input。
func (s *Service) AdminRetentionCohorts(ctx context.Context, from, to time.Time) ([]RetentionCohortView, error) {
	fromDay := domain.TelemetryDay(from)
	toDay := domain.TelemetryDay(to)
	if !fromDay.Before(toDay) {
		return nil, fmt.Errorf("%w: 留存窗口无效：from=%s 必须早于 to=%s",
			ErrBadInput, fromDay.Format("2006-01-02"), toDay.Format("2006-01-02"))
	}
	// Asia/Shanghai 无夏令时，业务日零点之间的差值就是整天数；
	// 用 AddDate 比较而不是 Sub/24h，避免以后换成有 DST 的时区时算错。
	spanDays := 0
	for d := fromDay; d.Before(toDay); d = d.AddDate(0, 0, 1) {
		spanDays++
	}
	if spanDays > MaxRetentionWindowDays {
		return nil, fmt.Errorf("%w: 留存窗口过大：%d 天超过上限 %d 天（from=%s to=%s）",
			ErrBadInput, spanDays, MaxRetentionWindowDays,
			fromDay.Format("2006-01-02"), toDay.Format("2006-01-02"))
	}

	rows, err := s.pool.Query(ctx, retentionCohortSQL,
		fromDay.Format("2006-01-02"), toDay.Format("2006-01-02"))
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
