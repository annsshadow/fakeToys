// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

// 赛季框架（t369）：seasons 表 + 赛季感知的任务周期。
//
// 设计：docs/work/laiyipao/notes/2026-12-19-008-season-framework-design.md。
// 默认全关：应用配置 SEASON_ENABLED=false 且 seasons.enabled=false 时，本文件的
// 所有读取都返回空，任务/配置行为与没有赛季时完全一致。
//
// 赛季窗口一律按**业务时区**（Asia/Shanghai，见 businessLocation）的 DATE 解释：
// [starts_on 00:00, ends_on+1 00:00)。

import (
	"context"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

// Season 是 seasons 表的一行。StartsOn/EndsOn 是 DATE（时间部分无意义）。
type Season struct {
	ID       int64     `json:"id"`
	Code     string    `json:"code"`
	Name     string    `json:"name"`
	StartsOn time.Time `json:"starts_on"`
	EndsOn   time.Time `json:"ends_on"`
	Enabled  bool      `json:"enabled"`
}

const seasonColumns = `id, code, name, starts_on, ends_on, enabled`

// seasonDay 把 DATE 归一到业务时区的自然日零点。
func seasonDay(d time.Time) time.Time {
	// 先换算到业务时区再取年月日：与 periodStart / seasonWindow 的日界保持一致。
	// （date 列读回的是 UTC 零点，+8h 不会跨日；time.Now() 在 UTC 宿主机上
	// 若不经 In(businessLocation) 会在北京 00:00–08:00 算成前一天。）
	lt := d.In(businessLocation)
	return time.Date(lt.Year(), lt.Month(), lt.Day(), 0, 0, 0, 0, businessLocation)
}

// seasonWindow 返回 now 所属的赛季：[starts_on 00:00, ends_on+1 00:00)，业务时区。
//
// 边界：ends_on 当天 23:59:59 仍属本季；ends_on+1 的 00:00 起不再属本季。
// 没有命中（空档/未启用）返回 (nil, false)。
func seasonWindow(now time.Time, seasons []Season) (*Season, bool) {
	lt := now.In(businessLocation)
	for i := range seasons {
		s := &seasons[i]
		start := seasonDay(s.StartsOn)
		end := seasonDay(s.EndsOn).AddDate(0, 0, 1)
		if !lt.Before(start) && lt.Before(end) {
			return s, true
		}
	}
	return nil, false
}

// taskPeriodStart 是 periodStart 的赛季感知版：scope=season 用赛季首日。
//
// ok=false 表示「当前没有启用赛季」：调用方必须按无赛季处理（空列表 /
// 不可领取），不能拿零值日期继续查库。其它 scope 完全走 periodStart 原语义。
func taskPeriodStart(now time.Time, scope string, season *Season) (time.Time, bool) {
	if scope != "season" {
		return periodStart(now, scope), true
	}
	if season == nil {
		return time.Time{}, false
	}
	return seasonDay(season.StartsOn), true
}

func scanSeasons(rows pgx.Rows) ([]Season, error) {
	defer rows.Close()
	out := []Season{}
	for rows.Next() {
		var v Season
		if err := rows.Scan(&v.ID, &v.Code, &v.Name, &v.StartsOn, &v.EndsOn, &v.Enabled); err != nil {
			return nil, err
		}
		out = append(out, v)
	}
	return out, rows.Err()
}

const seasonSelect = `SELECT ` + seasonColumns + ` FROM seasons WHERE enabled ORDER BY starts_on DESC`

// loadSeasons 是 seasonCache 的 loader（只读启用的赛季；部分唯一索引保证最多一行）。
func (s *Service) loadSeasons(ctx context.Context) ([]Season, error) {
	rows, err := s.pool.Query(ctx, seasonSelect)
	if err != nil {
		return nil, fmt.Errorf("load seasons: %w", err)
	}
	return scanSeasons(rows)
}

// Seasons 返回全部启用赛季（TTL 缓存）。配置开关关闭时返回 nil，不查库。
func (s *Service) Seasons(ctx context.Context) ([]Season, error) {
	if !s.Cfg().SeasonEnabled {
		return nil, nil
	}
	return s.seasonCache.getOrLoad(ctx, nowFunc(), s.Cfg().TasksCacheTTL, s.loadSeasons)
}

// CurrentSeason 返回 now 所属的启用赛季；没有则 (nil, nil)。
func (s *Service) CurrentSeason(ctx context.Context) (*Season, error) {
	seasons, err := s.Seasons(ctx)
	if err != nil {
		return nil, err
	}
	season, _ := seasonWindow(nowFunc(), seasons)
	return season, nil
}

// seasonsForTx 是**事务内**的赛季读取：命中走内存，未命中用事务自己的连接
// （与 taskConfigsForTx 同一理由：事务内不得用 getOrLoad，见 ttlcache.go 的 R82 注释）。
func (s *Service) seasonsForTx(ctx context.Context, tx pgx.Tx, now time.Time) ([]Season, error) {
	if !s.Cfg().SeasonEnabled {
		return nil, nil
	}
	ttl := s.Cfg().TasksCacheTTL
	if v, ok := s.seasonCache.get(now, ttl); ok {
		return v, nil
	}
	// #744：记录 gen，避免 tx 读取与后台 AdminUpdateSeason 的 flush 并发时，
	// 旧事务把已失效的赛季配置写回缓存（绕过 getOrLoad 的 gen 保护）。
	gen := s.seasonCache.snapshotGen()
	rows, err := tx.Query(ctx, seasonSelect)
	if err != nil {
		return nil, fmt.Errorf("load seasons: %w", err)
	}
	out, err := scanSeasons(rows)
	if err != nil {
		return nil, err
	}
	s.seasonCache.putIfGen(out, now, gen)
	return out, nil
}

// AdminSeasons 返回全部赛季（含未启用，后台用；不走缓存）。
func (s *Service) AdminSeasons(ctx context.Context) ([]Season, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT `+seasonColumns+` FROM seasons ORDER BY starts_on DESC, id DESC`)
	if err != nil {
		return nil, fmt.Errorf("load seasons: %w", err)
	}
	return scanSeasons(rows)
}

// AdminUpdateSeason 启停/改期。enabled/startsOn/endsOn 为 nil 表示不改该列。
//
// 校验：窗口必须有序（DB CHECK 也守）；把第二个赛季设为 enabled 时唯一部分索引
// 会报错，这里翻成可读错误（不静默关掉别的赛季）。
func (s *Service) AdminUpdateSeason(ctx context.Context, id int64, enabled *bool,
	startsOn, endsOn *time.Time, audit ...AdminAuditCtx) (Season, error) {
	var v Season
	err := s.DB.Tx(ctx, func(tx txType) error {
		if err := tx.QueryRow(ctx, `
			UPDATE seasons SET
			  enabled  = COALESCE($2, enabled),
			  starts_on = COALESCE($3, starts_on),
			  ends_on   = COALESCE($4, ends_on),
			  updated_at = now()
			WHERE id = $1
			RETURNING `+seasonColumns, id, enabled, startsOn, endsOn).
			Scan(&v.ID, &v.Code, &v.Name, &v.StartsOn, &v.EndsOn, &v.Enabled); err != nil {
			return err
		}
		// 与其它后台写同一口径：值钱/影响玩法面的动作必须与业务同一事务留审计。
		if len(audit) > 0 {
			return s.AuditTx(ctx, tx, audit[0], "update_season", strconv.FormatInt(id, 10),
				map[string]any{"enabled": enabled, "starts_on": startsOn, "ends_on": endsOn})
		}
		return nil
	})
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) {
			return Season{}, fmt.Errorf("%w: season %d", ErrNotFound, id)
		}
		switch {
		case strings.Contains(err.Error(), "uq_seasons_single_enabled"):
			return Season{}, fmt.Errorf("%w: 已存在另一个启用赛季，请先停用它", ErrBadInput)
		case strings.Contains(err.Error(), "seasons_window_ordered"):
			return Season{}, fmt.Errorf("%w: ends_on 必须不早于 starts_on", ErrBadInput)
		}
		return Season{}, fmt.Errorf("update season: %w", err)
	}
	// 赛季数据变了：配置缓存（/config 的 version）与赛季缓存都要立刻失效。
	s.seasonCache.flush()
	s.configMemo.mu.Lock()
	s.configMemo.valid = false
	s.configMemo.mu.Unlock()
	return v, nil
}
