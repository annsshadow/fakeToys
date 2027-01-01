// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// R18 运营看板反应伤害贡献聚合（辅助分析维度）。
// 权威次数仍来自 dashboard_reaction_counts（stats.go 的 Dashboard.ReactionUsage），
// 本文件只用 R15 已落库的 reaction_timeline.events.damage 补充「打出多少伤害」；
// 不改结算、不改 score/loot/星级、不参与 replay_hash。

import (
	"context"
	"math"
	"sort"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

const reactionDamageWindowDays = 30

type ReactionDamageImpactItem struct {
	Reaction       string  `json:"reaction"`
	TotalDamage    int64   `json:"total_damage"`
	DamageSharePct float64 `json:"damage_share_pct"`
	Events         int64   `json:"events"`
	Count          int64   `json:"count"`
}

type ReactionDamageImpactResp struct {
	WindowDays         int                        `json:"window_days"`
	WindowFrom         string                     `json:"window_from"`
	WindowTo           string                     `json:"window_to"`
	ExcludedOldBattles int                        `json:"excluded_old_battles"`
	Items              []ReactionDamageImpactItem `json:"items"`
}

// AggregateReactionDamageImpact 把已展开的逐次事件按反应 key 聚合。
// authCounts 是 dashboard_reaction_counts 的权威次数（不能用 events 冒充）。
func AggregateReactionDamageImpact(events []domain.ReactionTimelineEvent, authCounts map[string]int64, excluded int, now time.Time) ReactionDamageImpactResp {
	valid := validReactionKeys()
	type acc struct{ damage, events int64 }
	agg := map[string]*acc{}
	ensure := func(k string) *acc {
		if a := agg[k]; a != nil {
			return a
		}
		a := &acc{}
		agg[k] = a
		return a
	}
	// 先以权威次数建行：R15 之前旧战报无 timeline 伤害事件，但 dashboard_reaction_counts
	// 仍有该 reaction 的权威次数。只按 events 建行会丢掉这些行，让看板 count 之和
	// 小于权威总数（无声数据不一致）。与 me 版 AggregateMeReactionDamageImpact 同口径。
	for k, c := range authCounts {
		if !valid[k] || c <= 0 {
			continue
		}
		ensure(k)
	}
	for _, ev := range events {
		if !valid[ev.Reaction] {
			continue
		}
		a := ensure(ev.Reaction)
		a.damage += int64(ev.Damage)
		a.events++
	}
	items := make([]ReactionDamageImpactItem, 0, len(agg))
	for key, a := range agg {
		items = append(items, ReactionDamageImpactItem{Reaction: key, TotalDamage: a.damage, Events: a.events, Count: authCounts[key]})
	}
	return finalizeReactionDamageImpact(items, excluded, now)
}

func validReactionKeys() map[string]bool {
	m := make(map[string]bool)
	for _, spec := range domain.AllReactionSpecs() {
		m[string(spec.Key)] = true
	}
	return m
}

// finalizeReactionDamageImpact 统一算占比、排序、窗口与空态。
func finalizeReactionDamageImpact(items []ReactionDamageImpactItem, excluded int, now time.Time) ReactionDamageImpactResp {
	var total int64
	for _, it := range items {
		if it.TotalDamage > 0 {
			total += it.TotalDamage
		}
	}
	for i := range items {
		if total == 0 {
			items[i].DamageSharePct = 0
		} else {
			items[i].DamageSharePct = math.Round(float64(items[i].TotalDamage)/float64(total)*1000) / 10
		}
	}
	sort.Slice(items, func(i, j int) bool {
		if items[i].DamageSharePct != items[j].DamageSharePct {
			return items[i].DamageSharePct > items[j].DamageSharePct
		}
		return items[i].Reaction < items[j].Reaction
	})
	if items == nil {
		items = []ReactionDamageImpactItem{}
	}
	from, to := businessWindowLabels(now, reactionDamageWindowDays)
	return ReactionDamageImpactResp{
		WindowDays:         reactionDamageWindowDays,
		WindowFrom:         from,
		WindowTo:           to,
		ExcludedOldBattles: excluded,
		Items:              items,
	}
}

// AdminReactionDamageImpact 从 battle_records.reaction_timeline 展开事件，聚合近 30 天真实伤害。
// 口径：先按 created_at 窗口过滤（走 idx_battle_records_created 索引），再展开 JSONB；
// 无时间线/events 为空的窗口内旧战报计入 excluded_old_battles，如实标注不假装全量。
func (s *Service) AdminReactionDamageImpact(ctx context.Context) (ReactionDamageImpactResp, error) {
	now := time.Now()
	from, to := businessDayWindow(now, reactionDamageWindowDays)
	keys := make([]string, 0)
	valid := validReactionKeys()
	for _, spec := range domain.AllReactionSpecs() {
		if valid[string(spec.Key)] {
			keys = append(keys, string(spec.Key))
		}
	}
	rows, err := s.pool.Query(ctx, `
		SELECT e->>'reaction' AS reaction,
		       SUM((e->>'damage')::bigint) AS total_damage,
		       COUNT(*) AS events
		  FROM battle_records br,
		       jsonb_array_elements(br.reaction_timeline->'events') AS e
		 WHERE br.created_at >= $1 AND br.created_at < $2
		   AND br.reaction_timeline->>'schema_version' = $4
		   AND e->>'reaction' = ANY($3)
		 GROUP BY e->>'reaction'`, from, to, keys, domain.ReactionTimelineSchemaVersion)
	if err != nil {
		return ReactionDamageImpactResp{}, err
	}
	type aggRow struct {
		key            string
		damage, events int64
	}
	var aggs []aggRow
	for rows.Next() {
		var a aggRow
		if err := rows.Scan(&a.key, &a.damage, &a.events); err != nil {
			rows.Close()
			return ReactionDamageImpactResp{}, err
		}
		aggs = append(aggs, a)
	}
	if err := rows.Err(); err != nil {
		rows.Close()
		return ReactionDamageImpactResp{}, err
	}
	rows.Close()
	// 权威次数：与 Dashboard.ReactionUsage 同源（物化视图，非时间线事件数）。
	countRows, err := s.pool.Query(ctx, `SELECT reaction, SUM(count) FROM dashboard_reaction_counts GROUP BY reaction`)
	if err != nil {
		return ReactionDamageImpactResp{}, err
	}
	authCounts := map[string]int64{}
	for countRows.Next() {
		var k string
		var c int64
		if err := countRows.Scan(&k, &c); err != nil {
			countRows.Close()
			return ReactionDamageImpactResp{}, err
		}
		authCounts[k] = c
	}
	if err := countRows.Err(); err != nil {
		countRows.Close()
		return ReactionDamageImpactResp{}, err
	}
	countRows.Close()
	var excluded int
	if err := s.pool.QueryRow(ctx, `
		SELECT COUNT(*) FROM battle_records
		 WHERE created_at >= $1 AND created_at < $2
		   AND (reaction_timeline IS NULL
		        OR reaction_timeline->>'schema_version' IS DISTINCT FROM $3
		        OR reaction_timeline->'events' IS NULL
		        OR jsonb_array_length(reaction_timeline->'events') = 0)`, from, to, domain.ReactionTimelineSchemaVersion).Scan(&excluded); err != nil {
		return ReactionDamageImpactResp{}, err
	}
	items := make([]ReactionDamageImpactItem, 0, len(aggs)+len(authCounts))
	seen := make(map[string]struct{}, len(aggs))
	for _, a := range aggs {
		seen[a.key] = struct{}{}
		items = append(items, ReactionDamageImpactItem{Reaction: a.key, TotalDamage: a.damage, Events: a.events, Count: authCounts[a.key]})
	}
	// #762: 权威反应次数存在但窗口内无时间线伤害行时，仍需保留该反应行（伤害/事件数为 0）。
	for k, c := range authCounts {
		if c <= 0 || !valid[k] {
			continue
		}
		if _, ok := seen[k]; ok {
			continue
		}
		items = append(items, ReactionDamageImpactItem{Reaction: k, Count: c})
	}
	return finalizeReactionDamageImpact(items, excluded, now), nil
}
