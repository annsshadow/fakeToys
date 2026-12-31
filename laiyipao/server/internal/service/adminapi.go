// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"crypto/rand"
	"encoding/csv"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/laiyipao/server/internal/domain"
)

// MaxAdminKeywordLen 是后台搜索词（`?keyword=`）的长度上限，**按字符数**。
//
// # 为什么需要它
//
// keyword 进的是 `%…%` 的 LIKE 模式，此前完全不限长。请求行本身受
// fasthttp 的 header 上限约束（默认 4KB），所以这不是远程 DoS ——
// 但实际后果有两条，都不需要恶意：
//
//  1. **运营从工单/聊天记录里粘贴一整段话**进来（这是最常见的触发），
//     服务端老老实实拿整段去全表 LIKE，结果必然是空集。
//     运营据此得出的结论是「查无此人」，而真正发生的是「整段被当成
//     一个整体去匹配」。这正是本项目反复修的「静默降级而不是失败」。
//  2. 4KB 的 LIKE 模式足以让全表扫描慢一个量级，而它耗的是后台自己
//     的连接池（逐行回退匹配，无法走索引）。
//
// 取 64 与 `MaxChallengeReplayHashLen` 同量级：玩家昵称是几个到十几个
// 字符，64 已经比任何真实昵称/关卡名都长 —— 它拒绝的只是「传一段文章」。
const MaxAdminKeywordLen = 64

// trimAdminKeyword 归一化后台搜索词：去首尾空白 + 长度上限。
//
// ⚠️ 两个调用点（`AdminListLevels` / `AdminListUsers`）必须走同一个函数。
//
// LIKE 转义目前就是**两份拷贝**：`adminapi.go` 与 `stats.go` 各写了一遍
// 同一个 Replacer（见第 118 轮的注释）。同一个语义写两遍就会分叉 ——
// 上一轮补转义时，两处是靠人记得才一起改的，不是靠结构保证的。
// 上界比转义更容易漏：漏了转义至少还在功能上看得见，漏了上界
// 什么都不会发生 —— 直到有人粘贴一整段话进来。
func trimAdminKeyword(keyword string) (string, error) {
	kw := strings.TrimSpace(keyword)
	if n := len([]rune(kw)); n > MaxAdminKeywordLen {
		return "", fmt.Errorf("%w: 查询参数 keyword 长 %d 字，上限 %d（昵称与关卡名都远短于此）",
			ErrBadInput, n, MaxAdminKeywordLen)
	}
	return kw, nil
}

// AdminListLevels 返回关卡列表（含真实通关率，供运营判断难度）。
//
// chapter > 0 时按章节过滤，keyword 非空时按关卡名模糊过滤。
// ⚠️ 第 111 轮：这两个参数此前在 handler 层就被丢弃了——
// UI 发 `?chapter=3&keyword=哨站`，服务端一个都不看，永远回全量 100 关。
// 运营选「第 3 章」看到 100 关，会以为「该章无数据」或干脆不看。
// keyword 进 LIKE 前必须转义 `%` / `_` / `\`——
// 搜索 "100%" 退化成全表匹配是「输入了东西却得到无过滤结果」。
// AdminListLevels 列出关卡（运营后台列表）。
//
// ⚠️ 2026-10-21（P3-4）：现在带 `limit`/`offset` 分页，且 `total` 是
// **真实总数**（COUNT(*)），不再是 `len(out)`。
//
// 此前 `total` 就是 `len(out)` —— 在没有分页时它恰好等于真实总数，
// 看起来是对的；但一旦加了 limit，它就变成了「这次返回了几行」，
// 于是前端分页器会显示「共 50 条」而实际有 100 关。
//
// ⚠️ t956：与其它后台列表统一分页口径（clampLimit：缺省 50、上限 200）。
// 此前 limit<=0 表示「不限制」（负数也算），且 offset 只在 limit>0 时
// 拼进 SQL —— 客户端发 `?offset=50` 不带 limit 时，offset 被静默忽略，
// 永远拿到第一页。现在 offset 负数归零并始终生效。
func (s *Service) AdminListLevels(ctx context.Context, chapter int, keyword string, limit, offset int) ([]AdminLevelView, int64, error) {
	limit = clampLimit(limit, 50, 200)
	if offset < 0 {
		offset = 0
	}
	// 第 64 轮：`LEFT JOIN battle_records` + `GROUP BY level_id` 实测 245ms
	//（单跑）/ 501ms（并发 10），是管理端按总耗时排序的第一名。
	// 改为读 R63 建立的 `dashboard_battle_stats`（迁移 00025/00026），
	// 每关只有一行，不再需要聚合；`avg_wave = wave_sum / attempts`
	// 与旧的 `AVG(wave_reached)` 在 numeric 除法下逐位相等。
	query := `
		SELECT l.id, l.chapter, l.name, l.seed, l.base_hp, l.wave_count, l.difficulty,
		       l.energy_cost, l.star_targets, l.terrain_config, l.is_boss, l.enabled,
		       COALESCE(s.attempts, 0) AS attempts,
		       COALESCE(s.wins, 0) AS clears,
		       COALESCE(s.wave_sum::numeric / NULLIF(s.attempts, 0), 0) AS avg_wave
		FROM levels l
		-- R149：计数器按 shard 分片，先按 level_id 合并再 JOIN。
		LEFT JOIN (
			SELECT level_id,
			       SUM(attempts)     AS attempts,
			       SUM(wins)         AS wins,
			       SUM(wave_sum)     AS wave_sum
			  FROM dashboard_battle_stats
			 GROUP BY level_id
		) s ON s.level_id = l.id`
	var args []any
	conds := []string{}
	if chapter > 0 {
		args = append(args, chapter)
		conds = append(conds, fmt.Sprintf("l.chapter = $%d", len(args)))
	}
	// keyword 进 LIKE 前必须转义 `%` / `_` / `\`——
	// 搜索 "100%" 退化成全表匹配是「输入了东西却得到无过滤结果」。
	//
	// 第 154 轮补上长度上限：上界与转义是**两件事**，转义保证
	// 「输入被当成字面量」，上界保证「输入不会长到没有意义」。
	// 详见 trimAdminKeyword 的说明。
	kw, err := trimAdminKeyword(keyword)
	if err != nil {
		return nil, 0, err
	}
	if kw != "" {
		escaped := strings.NewReplacer(`\`, `\\`, `%`, `\%`, `_`, `\_`).Replace(kw)
		args = append(args, "%"+escaped+"%")
		conds = append(conds, fmt.Sprintf("l.name ILIKE $%d ESCAPE '\\'::char", len(args)))
	}
	whereClause := ""
	if len(conds) > 0 {
		whereClause = " WHERE " + strings.Join(conds, " AND ")
		query += "\n		" + whereClause
	}
	query += `
		ORDER BY l.id`
	// 真实总数：与列表用**同一组过滤条件**（否则分页器的「共 N 条」和
	// 实际能翻到的条数对不上 —— 那是最容易被当成「数据丢了」的形状）。
	var total int64
	if err := s.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM levels l`+whereClause, args...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin levels count: %w", err)
	}
	args = append(args, limit)
	query += fmt.Sprintf("\n LIMIT $%d", len(args))
	if offset > 0 {
		args = append(args, offset)
		query += fmt.Sprintf(" OFFSET $%d", len(args))
	}
	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, 0, fmt.Errorf("admin levels: %w", err)
	}
	defer rows.Close()

	var out []AdminLevelView
	for rows.Next() {
		var (
			id, chapter, waveCount, difficulty, energyCost int
			name                                           string
			seed, baseHP                                   int64
			starRaw, terrainRaw                            []byte
			isBoss, enabled                                bool
			attempts, clears                               int64
			avgWave                                        float64
		)
		if err := rows.Scan(&id, &chapter, &name, &seed, &baseHP, &waveCount, &difficulty,
			&energyCost, &starRaw, &terrainRaw, &isBoss, &enabled,
			&attempts, &clears, &avgWave); err != nil {
			return nil, 0, err
		}
		var stars []int64
		var terrain []domain.TerrainPlacement
		// 第 146 轮：fail-loud（AGENTS #11）。这两列是生成器写入的 jsonb，
		// 正常必为合法数组。`_ =` 会把「列被写坏 / jsonb 变 null」静默吞掉，
		// 后台关卡列表就把该关的星级门槛与地形显示成空 —— 运营误以为「这关没门槛/没地形」。
		// 与第 125 轮（审计 `{}` 谎言）/ 第 144 轮（漏斗查错句柄）同族：出错必须响。
		if err := json.Unmarshal(starRaw, &stars); err != nil {
			return nil, 0, fmt.Errorf("admin levels: 关卡 %d 的 star_targets 非法 jsonb: %w", id, err)
		}
		if err := json.Unmarshal(terrainRaw, &terrain); err != nil {
			return nil, 0, fmt.Errorf("admin levels: 关卡 %d 的 terrain_config 非法 jsonb: %w", id, err)
		}

		clearRate := 0.0
		if attempts > 0 {
			clearRate = float64(clears) * 100 / float64(attempts)
		}
		out = append(out, AdminLevelView{
			ID: id, Chapter: chapter, Name: name,
			// seed is a STRING on purpose: it is a 64-bit LCG value
			// (e.g. -7046029255919282421) and past 2^53 a JS Number loses
			// precision. The admin TS contract has always typed it string.
			// See routes_e2e_test.go seed_str for the player-side twin.
			Seed:          strconv.FormatInt(seed, 10),
			BaseHP:        baseHP,
			WaveCount:     waveCount,
			Difficulty:    difficulty,
			EnergyCost:    energyCost,
			StarTargets:   stars,
			TerrainConfig: terrain,
			IsBoss:        isBoss,
			Enabled:       enabled,
			Attempts:      attempts,
			Clears:        clears,
			ClearRate:     clearRate,
			AvgWave:       avgWave,
			// 23rd product decision (route b: the generator stays
			// authoritative). List rows carry these too, otherwise ops sees
			// the edited HP in the table with no way to know it does not
			// reach players.
			PlayerAuthority:  playerAuthorityTable,
			AppliedToPlayers: tableAuthorityAppliedToPlayers,
		})
	}
	return out, total, rows.Err()
}

// AdminLevelRow 读回**单行**关卡配置（来自 `levels` 表）。
//
// # 它与 `domain.GenerateLevel` 的关系（第 107 轮 → 2026-12-15 D1 表权威）
//
//	AdminLevelRow        → 读库，返回运营改过的值
//	domain.GenerateLevel → **纯函数**，只从 ChapterOf + LCG 算，从不查库
//
// 第 107 轮时两者不同源：运营改关卡后，`GET /levels/:id` 与 `LoadGameConfig`
// 仍走生成器，玩家拿不到改动；当时这是需要产品决策的已知边界。
// 2026-12-15 的 D1 表权威推翻了「路线 b」：玩家侧也读 `levels` / `level_waves`
// （见 level_authority.go 的 PlayerLevel / LoadGameConfig），生成器只剩读库
// 故障时的降级，以及表里没有的派生字段（元素上限等）。
//
// 但 `AdminUpdateLevel` 的**响应**必须与自己的写入一致 —— 那没有决策空间。
//
// # 第 108 轮：形状与列表行**完全一致**
//
// 写后读回的行若缺 `attempts/clears/clear_rate/avg_wave`，
// 后台 `Object.assign(row, res.level)` 后列表统计列就停在上次刷新的值，
// 「改完刷新前后不一致」又回到第 107 轮修掉的同一种缺陷。
// 所以这里直接复用列表的 JOIN 查询（按 id 过滤），
// 保证「回读响应 = 刷新列表会看到的行」。
func (s *Service) AdminLevelRow(ctx context.Context, levelID int) (AdminLevelView, error) {
	var (
		id, chapter, waveCount, difficulty, energyCost int
		name                                           string
		seed, baseHP                                   int64
		starRaw, terrainRaw                            []byte
		isBoss, enabled                                bool
		attempts, clears                               int64
		avgWave                                        float64
	)
	err := s.pool.QueryRow(ctx, `
		SELECT l.id, l.chapter, l.name, l.seed, l.base_hp, l.wave_count, l.difficulty,
		       l.energy_cost, l.star_targets, l.terrain_config, l.is_boss, l.enabled,
		       COALESCE(s.attempts, 0) AS attempts,
		       COALESCE(s.wins, 0) AS clears,
		       COALESCE(s.wave_sum::numeric / NULLIF(s.attempts, 0), 0) AS avg_wave
		FROM levels l
		-- R149：与列表同口径，先按 level_id 合并分片行。
		LEFT JOIN (
			SELECT level_id,
			       SUM(attempts) AS attempts,
			       SUM(wins)     AS wins,
			       SUM(wave_sum) AS wave_sum
			  FROM dashboard_battle_stats
			 GROUP BY level_id
		) s ON s.level_id = l.id
		WHERE l.id = $1`, levelID).
		Scan(&id, &chapter, &name, &seed, &baseHP, &waveCount, &difficulty,
			&energyCost, &starRaw, &terrainRaw, &isBoss, &enabled,
			&attempts, &clears, &avgWave)
	if err != nil {
		return AdminLevelView{}, fmt.Errorf("level row %d: %w", levelID, err)
	}
	var stars []int64
	var terrain []domain.TerrainPlacement
	// 第 146 轮：fail-loud，见 AdminListLevels 同族说明。单关详情更不该静默吞坏数据。
	if err := json.Unmarshal(starRaw, &stars); err != nil {
		return AdminLevelView{}, fmt.Errorf("level row %d: star_targets 非法 jsonb: %w", levelID, err)
	}
	if err := json.Unmarshal(terrainRaw, &terrain); err != nil {
		return AdminLevelView{}, fmt.Errorf("level row %d: terrain_config 非法 jsonb: %w", levelID, err)
	}

	clearRate := 0.0
	if attempts > 0 {
		clearRate = float64(clears) * 100 / float64(attempts)
	}
	return AdminLevelView{
		ID: id, Chapter: chapter, Name: name,
		Seed:          strconv.FormatInt(seed, 10),
		BaseHP:        baseHP,
		WaveCount:     waveCount,
		Difficulty:    difficulty,
		EnergyCost:    energyCost,
		StarTargets:   stars,
		TerrainConfig: terrain,
		IsBoss:        isBoss,
		Enabled:       enabled,
		Attempts:      attempts,
		Clears:        clears,
		ClearRate:     clearRate,
		AvgWave:       avgWave,
		// 23rd product decision (route b: the generator stays authoritative).
		// These two fields make that machine-readable so the admin UI can say
		// "recorded, does not affect live players" instead of rendering the
		// write receipt as if it had taken effect.
		PlayerAuthority:  playerAuthorityTable,
		AppliedToPlayers: tableAuthorityAppliedToPlayers,
	}, nil
}

// AdminLevelWaves 返回某关的波次配置。
func (s *Service) AdminLevelWaves(ctx context.Context, levelID int) ([]AdminLevelWaveView, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT wave_index, spawns FROM level_waves WHERE level_id = $1 ORDER BY wave_index`, levelID)
	if err != nil {
		return nil, fmt.Errorf("admin waves: %w", err)
	}
	defer rows.Close()
	var out []AdminLevelWaveView
	for rows.Next() {
		var idx int
		var raw []byte
		if err := rows.Scan(&idx, &raw); err != nil {
			return nil, err
		}
		var spawns []domain.Spawn
		// 第 149 轮：fail-loud。level_waves 的波次坏掉时静默给空 spawns，
		// 运营会以为「这关没有刷怪」。
		if err := json.Unmarshal(raw, &spawns); err != nil {
			return nil, fmt.Errorf("admin level waves: 第 %d 波 spawns 非法 jsonb: %w", idx, err)
		}
		out = append(out, AdminLevelWaveView{WaveIndex: idx, Spawns: spawns})
	}
	return out, rows.Err()
}

// AdminUpdateLevelWaves 整关替换某关的波次编排（后台「波次编排」抽屉的写入口）。
//
// # 口径（产品已授权 captain 自行拍板）
//
//   - 整关替换：请求里的 waves 就是这关之后全部的波次，旧行全部删除后重插。
//     增量合并会让「删掉一波」无从表达。
//   - wave_index 必须是 0..len-1 连续且唯一：引擎按索引顺序推进，空洞或
//     重号会让波次推进与「剩余多少波」的统计对不上，而不是报错。
//   - levels.wave_count 在同一事务里同步成 len(waves)：它是 /config 摘要与
//     玩家关卡详情的字段，不同步就会出现「表说 8 波、实际 2 波」。
//   - spawns 逐项校验（enemy_id 必须在 enemies 表里、count>=1、间隔与延迟
//     非负且有上限），因为 spawns 是 jsonb，数据库不会有外键替我们兜。
//
// 写成功后立刻失效玩家侧快照（D1 表权威的写后失效约定）。
func (s *Service) AdminUpdateLevelWaves(ctx context.Context, levelID int,
	waves []AdminLevelWaveView, audit ...AdminAuditCtx) ([]AdminLevelWaveView, error) {
	if len(waves) == 0 {
		return nil, fmt.Errorf("%w: 至少要有一波", ErrBadInput)
	}
	if len(waves) > 50 {
		return nil, fmt.Errorf("%w: 波次数最多 50 波，收到 %d", ErrBadInput, len(waves))
	}
	enemyIDs := make(map[int]bool)
	for i, w := range waves {
		if w.WaveIndex != i {
			return nil, fmt.Errorf("%w: 第 %d 项的 wave_index 是 %d，必须从 0 开始连续且唯一",
				ErrBadInput, i+1, w.WaveIndex)
		}
		if len(w.Spawns) == 0 {
			return nil, fmt.Errorf("%w: 第 %d 波没有任何刷怪", ErrBadInput, w.WaveIndex)
		}
		for j, sp := range w.Spawns {
			if sp.EnemyID <= 0 || sp.EnemyID > math.MaxInt32 {
				return nil, fmt.Errorf("%w: 第 %d 波第 %d 组的 enemy_id 必须是正整数",
					ErrBadInput, w.WaveIndex, j+1)
			}
			if sp.Count < 1 || sp.Count > 1000 {
				return nil, fmt.Errorf("%w: 第 %d 波第 %d 组的 count 必须在 1..1000",
					ErrBadInput, w.WaveIndex, j+1)
			}
			if sp.Interval < 0 || sp.Interval > 60_000 {
				return nil, fmt.Errorf("%w: 第 %d 波第 %d 组的 interval 必须在 0..60000 毫秒",
					ErrBadInput, w.WaveIndex, j+1)
			}
			if sp.Delay < 0 || sp.Delay > 600_000 {
				return nil, fmt.Errorf("%w: 第 %d 波第 %d 组的 delay 必须在 0..600000 毫秒",
					ErrBadInput, w.WaveIndex, j+1)
			}
			enemyIDs[sp.EnemyID] = true
		}
	}

	err := s.DB.Tx(ctx, func(tx txType) error {
		var exists bool
		if err := tx.QueryRow(ctx,
			`SELECT EXISTS(SELECT 1 FROM levels WHERE id = $1)`, levelID).Scan(&exists); err != nil {
			return fmt.Errorf("update waves: check level: %w", err)
		}
		if !exists {
			return fmt.Errorf("%w: 关卡 %d 不存在", ErrNotFound, levelID)
		}

		ids := make([]int, 0, len(enemyIDs))
		for id := range enemyIDs {
			ids = append(ids, id)
		}
		known := make(map[int]bool, len(ids))
		rows, err := tx.Query(ctx, `SELECT id FROM enemies WHERE id = ANY($1)`, ids)
		if err != nil {
			return fmt.Errorf("update waves: check enemies: %w", err)
		}
		for rows.Next() {
			var id int32
			if err := rows.Scan(&id); err != nil {
				rows.Close()
				return fmt.Errorf("update waves: scan enemy: %w", err)
			}
			known[int(id)] = true
		}
		rows.Close()
		if err := rows.Err(); err != nil {
			return fmt.Errorf("update waves: check enemies: %w", err)
		}
		for id := range enemyIDs {
			if !known[id] {
				return fmt.Errorf("%w: 敌人 %d 不存在", ErrBadInput, id)
			}
		}

		// 审计记「改前」：整关波次的原样快照（不是只记被动的字段）。
		before := make([]AdminLevelWaveView, 0, len(waves))
		brows, err := tx.Query(ctx,
			`SELECT wave_index, spawns FROM level_waves WHERE level_id = $1 ORDER BY wave_index`, levelID)
		if err != nil {
			return fmt.Errorf("update waves: read before: %w", err)
		}
		for brows.Next() {
			var idx int
			var raw []byte
			if err := brows.Scan(&idx, &raw); err != nil {
				brows.Close()
				return fmt.Errorf("update waves: scan before: %w", err)
			}
			var spawns []domain.Spawn
			if err := json.Unmarshal(raw, &spawns); err != nil {
				brows.Close()
				return fmt.Errorf("update waves: 第 %d 波旧 spawns 非法: %w", idx, err)
			}
			before = append(before, AdminLevelWaveView{WaveIndex: idx, Spawns: spawns})
		}
		brows.Close()
		if err := brows.Err(); err != nil {
			return fmt.Errorf("update waves: read before: %w", err)
		}

		if _, err := tx.Exec(ctx,
			`DELETE FROM level_waves WHERE level_id = $1`, levelID); err != nil {
			return fmt.Errorf("update waves: delete: %w", err)
		}
		args := []any{levelID}
		values := make([]string, 0, len(waves))
		for _, w := range waves {
			raw, err := json.Marshal(w.Spawns)
			if err != nil {
				return fmt.Errorf("update waves: marshal: %w", err)
			}
			args = append(args, w.WaveIndex, raw)
			values = append(values, fmt.Sprintf("($1, $%d, $%d)", len(args)-1, len(args)))
		}
		if _, err := tx.Exec(ctx,
			`INSERT INTO level_waves (level_id, wave_index, spawns) VALUES `+strings.Join(values, ", "),
			args...); err != nil {
			return fmt.Errorf("update waves: insert: %w", err)
		}
		if _, err := tx.Exec(ctx,
			`UPDATE levels SET wave_count = $2, updated_at = now() WHERE id = $1`,
			levelID, len(waves)); err != nil {
			return fmt.Errorf("update waves: sync wave_count: %w", err)
		}
		if len(audit) > 0 {
			return s.AuditTx(ctx, tx, audit[0], "update_level_waves",
				strconv.Itoa(levelID), map[string]any{"before": before, "waves": waves})
		}
		return nil
	})
	if err != nil {
		return nil, err
	}
	s.InvalidatePlayerLevels()
	return s.AdminLevelWaves(ctx, levelID)
}

// AdminRebuildLevelWaves 用生成器重建某一关的全部波次（后台「波次编排」抽屉）。
//
// # 为什么需要它
//
// 整关替换（AdminUpdateLevelWaves）要求运营自己把每一波改对；一旦某关的波次
// 被改坏，想要回到生成器的版本只能点「重新生成全部 100 关」。
// 那个操作覆盖所有关卡，代价与影响面都远超「修一关」。
//
// # 口径
//
//   - 波次内容以 domain.GenerateLevel(levelID) 为准：先删该关全部旧波次，
//     再按生成器的顺序写入（wave_index 即生成器的 Index，0..n-1）。
//   - levels.wave_count 在同一事务里同步为实际写入的波数：它是 /config 摘要
//     与玩家关卡详情的字段，不同步就会出现「表说 8 波、实际 2 波」。
//   - 审计与重建同生同死：detail 记重建前后的波数，事后能看出这次覆盖了多少。
//   - 关卡不存在返回 ErrNotFound（HTTP 404），不拿 999 关去跑生成器。
//   - 写成功后立刻失效玩家侧快照（D1 表权威的写后失效约定）。
func (s *Service) AdminRebuildLevelWaves(ctx context.Context, levelID int,
	audit ...AdminAuditCtx) ([]AdminLevelWaveView, error) {
	err := s.DB.Tx(ctx, func(tx txType) error {
		var exists bool
		if err := tx.QueryRow(ctx,
			`SELECT EXISTS(SELECT 1 FROM levels WHERE id = $1)`, levelID).Scan(&exists); err != nil {
			return fmt.Errorf("rebuild waves: check level: %w", err)
		}
		if !exists {
			return fmt.Errorf("%w: 关卡 %d 不存在", ErrNotFound, levelID)
		}
		// 生成器是纯函数；先确认关卡存在，不存在的 id 不进入生成路径。
		generated := domain.GenerateLevel(levelID)

		var beforeCount int
		if err := tx.QueryRow(ctx,
			`SELECT COUNT(*) FROM level_waves WHERE level_id = $1`, levelID).Scan(&beforeCount); err != nil {
			return fmt.Errorf("rebuild waves: read before: %w", err)
		}

		if _, err := tx.Exec(ctx,
			`DELETE FROM level_waves WHERE level_id = $1`, levelID); err != nil {
			return fmt.Errorf("rebuild waves: delete: %w", err)
		}
		for _, w := range generated.Waves {
			spawns, err := json.Marshal(w.Spawns)
			if err != nil {
				return fmt.Errorf("rebuild waves: marshal wave %d: %w", w.Index, err)
			}
			if _, err := tx.Exec(ctx,
				`INSERT INTO level_waves (level_id, wave_index, spawns) VALUES ($1,$2,$3)`,
				levelID, w.Index, spawns); err != nil {
				return fmt.Errorf("rebuild waves: insert wave %d: %w", w.Index, err)
			}
		}
		if _, err := tx.Exec(ctx,
			`UPDATE levels SET wave_count = $2, updated_at = now() WHERE id = $1`,
			levelID, len(generated.Waves)); err != nil {
			return fmt.Errorf("rebuild waves: sync wave_count: %w", err)
		}
		if len(audit) > 0 {
			return s.AuditTx(ctx, tx, audit[0], "rebuild_level_waves",
				strconv.Itoa(levelID), map[string]any{
					"before_wave_count": beforeCount,
					"after_wave_count":  len(generated.Waves),
				})
		}
		return nil
	})
	if err != nil {
		return nil, err
	}
	s.InvalidatePlayerLevels()
	return s.AdminLevelWaves(ctx, levelID)
}

// AdminSkills 返回技能与配方。
func (s *Service) AdminSkills(ctx context.Context) (AdminSkillsResp, error) {
	base, composite, err := s.fetchSkills(ctx)
	if err != nil {
		return AdminSkillsResp{}, err
	}
	return AdminSkillsResp{
		Items:   append(base, composite...),
		Recipes: domain.SeedRecipes,
	}, nil
}

func (s *Service) fetchSkills(ctx context.Context) (base, composite []AdminSkillView, err error) {
	//
	// ⚠️ 第 119 轮：基础/复合用**生成器种子成员**判定，不再用写死的 `id <= 24`。
	// 24 是魔法数字——当前 SeedSkills 恰好 1..24、SeedCompositeSkills 从 31 起，
	// 但它只反映「今天种子里有多少基础技能」：
	// 将来往 SeedSkills 加一个 id>24 的基础技能（seeder 会把它灌进 skills 表），
	// `id<=24` 会把它**静默归进复合桶**，后台分组从此漂移且无任何报错。
	// 基础技能的事实源是 `domain.SeedSkills`（skills 表就是它的种子），
	// 分类跟着种子走，加新技能自动跟上。
	baseIDs := make(map[int]bool, len(domain.SeedSkills))
	for _, sk := range domain.SeedSkills {
		baseIDs[sk.ID] = true
	}

	rows, qerr := s.pool.Query(ctx, `
		SELECT id, code, name, family, element, kind, descr, base_damage, heat_cost,
		       cooldown_ms, pierce, aoe_radius, apply_element, apply_stacks,
		       projectile_speed, chain, unlock_level
		FROM skills ORDER BY id`)
	if qerr != nil {
		return nil, nil, fmt.Errorf("fetch skills: %w", qerr)
	}
	defer rows.Close()
	for rows.Next() {
		var (
			id, heatCost, cooldown, pierce, aoe, stacks, speed, chain, unlock int
			code, name, family, element, kind, descr, applyElement            string
			baseDamage                                                        int64
		)
		if err := rows.Scan(&id, &code, &name, &family, &element, &kind, &descr,
			&baseDamage, &heatCost, &cooldown, &pierce, &aoe, &applyElement, &stacks,
			&speed, &chain, &unlock); err != nil {
			return nil, nil, err
		}
		item := AdminSkillView{
			ID: id, Code: code, Name: name, Family: family, Element: element,
			Kind: kind, Descr: descr, BaseDamage: baseDamage,
			HeatCost: heatCost, CooldownMs: cooldown, Pierce: pierce,
			AoeRadius: aoe, ApplyElement: applyElement, ApplyStacks: stacks,
			ProjectileSpeed: speed, Chain: chain, UnlockLevel: unlock,
		}
		if baseIDs[id] {
			base = append(base, item)
		} else {
			composite = append(composite, item)
		}
	}
	return base, composite, rows.Err()
}

// AdminEquipment 返回装备 / 宝石 / 皮肤 / 敌人抗性。
func (s *Service) AdminEquipment(ctx context.Context) (AdminEquipmentResp, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id, code, name, slot, tier, element, descr, base_armor, base_bonus_pct, unlock_level
		FROM equipment ORDER BY id`)
	if err != nil {
		return AdminEquipmentResp{}, fmt.Errorf("admin equipment: %w", err)
	}
	defer rows.Close()
	var equipment []AdminEquipmentView
	for rows.Next() {
		var (
			id, tier, armor, bonus, unlock   int
			code, name, slot, element, descr string
		)
		if err := rows.Scan(&id, &code, &name, &slot, &tier, &element, &descr,
			&armor, &bonus, &unlock); err != nil {
			return AdminEquipmentResp{}, err
		}
		equipment = append(equipment, AdminEquipmentView{
			ID: id, Code: code, Name: name, Slot: slot, Tier: tier,
			Element: element, Descr: descr, BaseArmor: armor,
			BaseBonusPct: bonus, UnlockLevel: unlock,
		})
	}
	if err := rows.Err(); err != nil {
		return AdminEquipmentResp{}, err
	}

	return AdminEquipmentResp{
		Equipment:      equipment,
		Gems:           domain.SeedGems,
		Qualifications: qualitiesFromDomain(),
		Skins:          domain.SeedSkins,
		Enemies:        domain.ScaleAllEnemies(),
		Reactions:      domain.AllReactionSpecs(),
		Mastery:        domain.AllMasteryFamilies(),
		RatingWeights:  domain.DefaultRatingWeights(),
	}, nil
}

// AdminListDefenses 返回全部防线。
//
// keyword / ownerID 均为可选筛选（2026-10-31 新一轮第 19 轮）：
// keyword 模糊匹配防线名或玩家昵称（`%`/`_`/`\` 转义为字面量），
// ownerID=0 不过滤。
func (s *Service) AdminListDefenses(ctx context.Context, limit, offset int, keyword string, ownerID int64, shielded *bool) ([]AdminDefenseView, int64, error) {
	limit = clampLimit(limit, 50, 200)
	kw, err := trimAdminKeyword(keyword)
	if err != nil {
		return nil, 0, err
	}
	escaped := strings.NewReplacer(`\`, `\\`, `%`, `\%`, `_`, `\_`).Replace(kw)
	pattern := "%" + escaped + "%"

	// ⚠️ R19：夹取必须发生在 **listArgs 构建之前**。
	// 改前是先把 offset 塞进 listArgs、夹取放在 COUNT 之后 —— 夹的是局部
	// 变量，SQL 参数里仍是 -1，PostgreSQL 报 `OFFSET must not be negative`
	// → 整页 500（同包其它列表函数早已夹取，唯独这里顺序错）。
	if offset < 0 {
		offset = 0
	}

	// COUNT：$1/$2 = kw/pattern，$3 = ownerID。
	countArgs := []any{kw, pattern, ownerID}
	listArgs := []any{limit, offset, kw, pattern, ownerID}
	where := `($3 = '' OR d.name ILIKE $4 OR u.nickname ILIKE $4)
	          AND ($5::bigint = 0 OR d.owner_id = $5)`
	// 护盾状态筛选（2026-11-01 新一轮第 100 轮）：三态。
	// 有护盾 = shielded_until 非空且未过期；nil 不过滤。
	if shielded != nil {
		where += ` AND ($6::boolean IS NULL OR (d.shielded_until IS NOT NULL AND d.shielded_until > now()) = $6)`
		countArgs = append(countArgs, shielded)
		listArgs = append(listArgs, shielded)
	}
	countWhere := strings.NewReplacer(`$3`, `$1`, `$4`, `$2`, `$5`, `$3`, `$6`, `$4`).Replace(where)

	var total int64
	if err := s.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM defenses d JOIN users u ON u.id = d.owner_id WHERE `+countWhere,
		countArgs...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin defenses: %w", err)
	}
	// ⚠️ 2026-10-21（二轮审计 P2-6）：补 offset ——
	// 此前只能看前 100 条，而 `total` 是全量 COUNT，于是
	// 「共 N 条防线」却只看得到 100 条（而且漏掉的是**弱**防线，
	// 因为按战力倒序）。负 offset 的夹取已上移到 listArgs 构建之前（R19）。
	rows, err := s.pool.Query(ctx, `
		SELECT d.id, d.owner_id, u.nickname, d.name, d.power, d.element_coverage,
		       d.mastery_done, d.wins, d.losses, d.shielded_until, d.updated_at,
		       d.snapshot_hash
		FROM defenses d JOIN users u ON u.id = d.owner_id
		WHERE `+where+`
		ORDER BY d.power DESC, d.id DESC LIMIT $1 OFFSET $2`, listArgs...)
	if err != nil {
		return nil, 0, fmt.Errorf("admin defenses: %w", err)
	}
	defer rows.Close()
	var out []AdminDefenseView
	for rows.Next() {
		var (
			id, ownerID, power, coverage, masteryDone, wins, losses int64
			ownerName, name                                         string
			snapshotHash                                            string
			shielded                                                *time.Time
			updated                                                 time.Time
		)
		if err := rows.Scan(&id, &ownerID, &ownerName, &name, &power, &coverage,
			&masteryDone, &wins, &losses, &shielded, &updated, &snapshotHash); err != nil {
			return nil, 0, err
		}
		out = append(out, AdminDefenseView{
			ID: id, OwnerID: ownerID, OwnerName: ownerName, Name: name,
			Power: power, ElementCoverage: int(coverage), MasteryDone: int(masteryDone),
			Wins: int(wins), Losses: int(losses), ShieldedUntil: shielded,
			UpdatedAt: updated,
			// 2026-10-21: the admin "defense watch" page ranks snapshot-hash
			// stability as its TOP concern, but the server never returned this
			// column -> the column was permanently blank and the concern was
			// invisible to the very page built to surface it.
			SnapshotHash: snapshotHash,
		})
	}
	return out, total, rows.Err()
}

// AdminDeleteDefense 删除玩家防线（2026-10-31 实质优化第 26 轮）。
//
// 防线名会显示在玩家端挑战列表/排行榜上，违规内容（侮辱、广告等）
// 运营此前只能看到、无法处理（玩家不主动改就一直挂着）。
// 删除后 `defense_challenges` 随外键 CASCADE 消失（玩家挑战历史
// 里对这条防线的记录也会消失 —— 可接受，见 MyChallengeHistory 注释）。
//
// R47：删除与审计同一事务。这是**不可逆**操作（防线本体与挑战历史一起
// 被 CASCADE 删掉，没有回收站）；审计此前在 handler 提交后补写、失败只
// 打日志，删掉一条违规防线后可以没有任何操作记录。
func (s *Service) AdminDeleteDefense(ctx context.Context, defenseID int64,
	audit ...AdminAuditCtx) error {
	return s.DB.Tx(ctx, func(tx txType) error {
		// R75：删除不可逆。记 before 摘要但不带 `snapshot` jsonb
		//（构筑快照体积大且 snapshot_hash 已能标识内容）。
		before, berr := auditRowSnapshot(ctx, tx, "defenses", defenseID, map[string]bool{
			"owner_id": true, "name": true, "power": true,
			"wins": true, "losses": true, "shielded_until": true, "snapshot_hash": true,
		})
		if berr != nil {
			if errors.Is(berr, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 防线 %d 不存在", ErrNotFound, defenseID)
			}
			return fmt.Errorf("snapshot defense before delete: %w", berr)
		}
		ct, err := tx.Exec(ctx, `DELETE FROM defenses WHERE id = $1`, defenseID)
		if err != nil {
			return fmt.Errorf("delete defense: %w", err)
		}
		if ct.RowsAffected() == 0 {
			return fmt.Errorf("%w: 防线 %d 不存在", ErrNotFound, defenseID)
		}
		if len(audit) > 0 {
			return s.AuditTx(ctx, tx, audit[0], "delete_defense",
				strconv.FormatInt(defenseID, 10), map[string]any{"before": before})
		}
		return nil
	})
}

// AdminDefenseChallengeView 是防线挑战记录的一行（2026-10-31 新一轮第 30 轮）。
type AdminDefenseChallengeView struct {
	ID                 int64          `json:"id"`
	DefenseID          int64          `json:"defense_id"`
	DefenseName        string         `json:"defense_name"`
	ChallengerID       int64          `json:"challenger_id"`
	ChallengerNickname string         `json:"challenger_nickname"`
	Won                bool           `json:"won"` // 挑战者是否获胜
	DurationMs         int            `json:"duration_ms"`
	HpLeftPct          int            `json:"hp_left_pct"`
	Loot               map[string]int `json:"loot"`
	CreatedAt          time.Time      `json:"created_at"`
}

// AdminListDefenseChallenges 返回防线挑战记录列表。
//
// 后台此前只有防线列表（含胜负计数），没有挑战**明细** —— 运营想回答
// 「这条防线被谁挑战过 / 某个玩家挑战了哪些防线 / 某天有多少挑战」，
// 只能直接查库。这里补上全局挑战记录视图。
//
// defenseID / challengerID / dateFrom / dateTo 均为可选筛选
// （0 或 nil 表示不过滤，created_at 开区间）。
func (s *Service) AdminListDefenseChallenges(ctx context.Context, limit, offset int, defenseID, challengerID int64, dateFrom, dateTo *time.Time) ([]AdminDefenseChallengeView, int64, error) {
	limit = clampLimit(limit, 50, 200)
	if offset < 0 {
		offset = 0
	}
	// 列表查询的 $1/$2 是 limit/offset，筛选从 $3 起；
	// COUNT 查询没有 limit/offset，筛选映射到 $1/$2/$3/$4。
	where := `($3::bigint = 0 OR dc.defense_id = $3)
	          AND ($4::bigint = 0 OR dc.challenger_id = $4)
	          AND ($5::timestamptz IS NULL OR dc.created_at >= $5)
	          AND ($6::timestamptz IS NULL OR dc.created_at < $6)`
	countArgs := []any{defenseID, challengerID, dateFrom, dateTo}
	listArgs := []any{limit, offset, defenseID, challengerID, dateFrom, dateTo}
	countWhere := strings.NewReplacer(`$3`, `$1`, `$4`, `$2`, `$5`, `$3`, `$6`, `$4`).Replace(where)

	var total int64
	if err := s.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM defense_challenges dc WHERE `+countWhere,
		countArgs...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin defense challenges count: %w", err)
	}
	rows, err := s.pool.Query(ctx, `
		SELECT dc.id, dc.defense_id, COALESCE(d.name, ''), dc.challenger_id,
		       COALESCE(u.nickname, ''), dc.won, dc.duration_ms, dc.hp_left_pct,
		       dc.loot, dc.created_at
		FROM defense_challenges dc
		JOIN defenses d ON d.id = dc.defense_id
		LEFT JOIN users u ON u.id = dc.challenger_id
		WHERE `+where+`
		ORDER BY dc.id DESC LIMIT $1 OFFSET $2`, listArgs...)
	if err != nil {
		return nil, 0, fmt.Errorf("admin defense challenges: %w", err)
	}
	defer rows.Close()

	out := []AdminDefenseChallengeView{}
	for rows.Next() {
		var v AdminDefenseChallengeView
		var lootRaw []byte
		if err := rows.Scan(&v.ID, &v.DefenseID, &v.DefenseName, &v.ChallengerID,
			&v.ChallengerNickname, &v.Won, &v.DurationMs, &v.HpLeftPct,
			&lootRaw, &v.CreatedAt); err != nil {
			return nil, 0, err
		}
		if err := json.Unmarshal(lootRaw, &v.Loot); err != nil {
			return nil, 0, fmt.Errorf("unmarshal defense challenge loot: %w", err)
		}
		out = append(out, v)
	}
	return out, total, rows.Err()
}

// AdminExportDefenseChallenges 导出防线挑战记录为 CSV（2026-10-31 新一轮第 32 轮）。
//
// 与用户/战报导出同族：运营做防线生态分析需要全量快照而不是分页。
// 过滤条件与列表一致（defense_id / challenger_id / date_from / date_to），
// 上限 100_000 行；UTF-8 BOM（Excel 中文兼容）。loot 转可读文本
// （`coin:100 gem:5`），与公告/兑换码导出的 reward 格式一致。
func (s *Service) AdminExportDefenseChallenges(ctx context.Context, defenseID, challengerID int64, dateFrom, dateTo *time.Time) ([]byte, error) {
	where := `($1::bigint = 0 OR dc.defense_id = $1)
	          AND ($2::bigint = 0 OR dc.challenger_id = $2)
	          AND ($3::timestamptz IS NULL OR dc.created_at >= $3)
	          AND ($4::timestamptz IS NULL OR dc.created_at < $4)`
	rows, err := s.pool.Query(ctx, `
		SELECT dc.id, dc.defense_id, COALESCE(d.name, ''), dc.challenger_id,
		       COALESCE(u.nickname, ''), dc.won, dc.duration_ms, dc.hp_left_pct,
		       dc.loot, dc.created_at
		FROM defense_challenges dc
		JOIN defenses d ON d.id = dc.defense_id
		LEFT JOIN users u ON u.id = dc.challenger_id
		WHERE `+where+`
		ORDER BY dc.id DESC LIMIT 100001`, defenseID, challengerID, dateFrom, dateTo)
	if err != nil {
		return nil, fmt.Errorf("export defense challenges: %w", err)
	}
	defer rows.Close()

	buf := s.newExportBuffer()
	buf.WriteString("\xEF\xBB\xBF")
	w := csv.NewWriter(buf)
	header := []string{
		"id", "defense_id", "defense_name", "challenger_id", "challenger_nickname",
		"won", "duration_ms", "hp_left_pct", "loot", "created_at",
	}
	if err := w.Write(header); err != nil {
		return nil, fmt.Errorf("write csv header: %w", err)
	}

	n := 0
	for rows.Next() {
		n++
		var id, defenseID2, challengerID2, duration, hp int64
		var defenseName, challengerNickname string
		var won bool
		var lootRaw []byte
		var createdAt time.Time
		if err := rows.Scan(&id, &defenseID2, &defenseName, &challengerID2,
			&challengerNickname, &won, &duration, &hp, &lootRaw, &createdAt); err != nil {
			return nil, fmt.Errorf("scan export defense challenge: %w", err)
		}
		loot := map[string]int{}
		if err := json.Unmarshal(lootRaw, &loot); err != nil {
			return nil, fmt.Errorf("unmarshal export defense challenge loot: %w", err)
		}
		rec := []string{
			strconv.FormatInt(id, 10),
			strconv.FormatInt(defenseID2, 10),
			defenseName,
			strconv.FormatInt(challengerID2, 10),
			challengerNickname,
			strconv.FormatBool(won),
			strconv.FormatInt(duration, 10),
			strconv.FormatInt(hp, 10),
			formatRewardText(loot),
			createdAt.UTC().Format(time.RFC3339),
		}
		if err := writeCSVRow(w, rec); err != nil {
			return nil, fmt.Errorf("write csv row: %w", err)
		}
	}
	// 迭代中途断连会让 rows.Next() 静默变 false —— 不查 rows.Err() 就会把
	// 截断的 CSV 当成功返回（其余 8 个导出都有这道检查，唯二漏网）。
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("iterate export defense challenges: %w", err)
	}
	if n > adminExportMaxRows {
		return nil, exportTooLarge(n)
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return nil, fmt.Errorf("flush csv: %w", err)
	}
	return buf.Bytes(), nil
}

// formatRewardText 把 `{coin:100, gem:5}` 转成 `coin:100 gem:5`
// （与公告/兑换码 CSV 导出的 reward 格式一致）。
func formatRewardText(m map[string]int) string {
	if len(m) == 0 {
		return ""
	}
	parts := make([]string, 0, len(m))
	for _, k := range []string{"coin", "gem", "energy", "keys"} {
		if v, ok := m[k]; ok {
			parts = append(parts, k+":"+strconv.Itoa(v))
		}
	}
	for k, v := range m {
		if k != "coin" && k != "gem" && k != "energy" && k != "keys" {
			parts = append(parts, k+":"+strconv.Itoa(v))
		}
	}
	return strings.Join(parts, " ")
}

// AdminListOrders 返回支付订单列表（2026-10-31 实质优化第 33 轮）。
//
// 后台此前只有 `AdminEconomy` 里的订单**计数**（paid/pending），
// 没有订单明细 —— 玩家反馈「扣款了没到账」时运营无从查起。
func (s *Service) AdminListOrders(ctx context.Context, limit, offset int, status string, dateFrom, dateTo *time.Time, provider string) ([]AdminOrderView, int64, error) {
	limit = clampLimit(limit, 50, 200)
	if offset < 0 {
		offset = 0
	}
	status = strings.TrimSpace(status)
	// 状态 + 日期范围（2026-10-31 新一轮第 16 轮）：可选筛选。
	// `$1 = ''` 是「不过滤」哨兵；`$2/$3` 是日期（nil → NULL，`IS NULL` 分支恒真）。
	// 列表查询的 limit/offset 占 $4/$5，COUNT 查询没有它们。
	where := `($1 = '' OR o.status = $1)
	          AND ($2::timestamptz IS NULL OR o.created_at >= $2)
	          AND ($3::timestamptz IS NULL OR o.created_at < $3)`
	countArgs := []any{status, dateFrom, dateTo}
	listArgs := []any{status, dateFrom, dateTo, limit, offset}
	// 渠道筛选（2026-11-01 新一轮第 67 轮）：空串不过滤。
	// 列表占 $6；COUNT 无 limit/offset，映射到 $4。
	provider = strings.TrimSpace(provider)
	if provider != "" {
		where += ` AND o.provider = $6`
		countArgs = append(countArgs, provider)
		listArgs = append(listArgs, provider)
	}
	countWhere := strings.ReplaceAll(where, "$6", "$4")

	var total int64
	if err := s.pool.QueryRow(ctx, `SELECT COUNT(*) FROM orders o WHERE `+countWhere, countArgs...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin orders count: %w", err)
	}
	rows, err := s.pool.Query(ctx, `
		SELECT o.id, o.user_id, COALESCE(u.nickname, ''), o.order_no, o.sku,
		       o.amount, o.status, o.provider, o.created_at, o.delivered_at
		FROM orders o
		LEFT JOIN users u ON u.id = o.user_id
		WHERE `+where+`
		ORDER BY o.id DESC LIMIT $4 OFFSET $5`, listArgs...)
	if err != nil {
		return nil, 0, fmt.Errorf("admin orders: %w", err)
	}
	defer rows.Close()
	// 非 nil 空切片：客户端对 null 调 .length 会抛（与项目其它列表一致）。
	out := []AdminOrderView{}
	for rows.Next() {
		var v AdminOrderView
		if err := rows.Scan(&v.ID, &v.UserID, &v.Nickname, &v.OrderNo, &v.SKU,
			&v.Amount, &v.Status, &v.Provider, &v.CreatedAt, &v.DeliveredAt); err != nil {
			return nil, 0, err
		}
		out = append(out, v)
	}
	return out, total, rows.Err()
}

// AdminExportOrders 返回支付订单 CSV（UTF-8 BOM，上限 10 万行）。
//
// 订单是玩家真金白银的支付记录，运营对账、客服核查「扣款了没到账」
// 需要全量快照，而列表只能分页看（2026-11-01 新一轮第 40 轮）。
// 与 AdminListOrders 同口径：状态 + 创建日期范围筛选，字段与列表行一致。
func (s *Service) AdminExportOrders(ctx context.Context, status string, dateFrom, dateTo *time.Time, provider string) ([]byte, error) {
	status = strings.TrimSpace(status)
	// 与 AdminListOrders 相同的 where（导出没有 limit/offset，参数就是 $1..$3）。
	where := `($1 = '' OR o.status = $1)
	          AND ($2::timestamptz IS NULL OR o.created_at >= $2)
	          AND ($3::timestamptz IS NULL OR o.created_at < $3)`
	args := []any{status, dateFrom, dateTo}
	// 渠道筛选（2026-11-01 新一轮第 67 轮）：与列表同口径，空串不过滤。
	provider = strings.TrimSpace(provider)
	if provider != "" {
		where += ` AND o.provider = $4`
		args = append(args, provider)
	}

	rows, err := s.pool.Query(ctx, `
		SELECT o.id, o.user_id, COALESCE(u.nickname, ''), o.order_no, o.sku,
		       o.amount, o.status, o.provider, o.created_at, o.delivered_at
		FROM orders o
		LEFT JOIN users u ON u.id = o.user_id
		WHERE `+where+`
		ORDER BY o.id DESC LIMIT 100001`, args...)
	if err != nil {
		return nil, fmt.Errorf("export orders: %w", err)
	}
	defer rows.Close()

	buf := s.newExportBuffer()
	buf.WriteString("\xEF\xBB\xBF")
	w := csv.NewWriter(buf)
	header := []string{
		"id", "user_id", "nickname", "order_no", "sku", "amount_cents",
		"status", "provider", "created_at", "delivered_at",
	}
	if err := w.Write(header); err != nil {
		return nil, fmt.Errorf("write csv header: %w", err)
	}

	n := 0
	for rows.Next() {
		n++
		var v AdminOrderView
		if err := rows.Scan(&v.ID, &v.UserID, &v.Nickname, &v.OrderNo, &v.SKU,
			&v.Amount, &v.Status, &v.Provider, &v.CreatedAt, &v.DeliveredAt); err != nil {
			return nil, fmt.Errorf("scan export order: %w", err)
		}
		delivered := ""
		if v.DeliveredAt != nil {
			delivered = v.DeliveredAt.UTC().Format(time.RFC3339)
		}
		rec := []string{
			strconv.FormatInt(v.ID, 10),
			strconv.FormatInt(v.UserID, 10),
			v.Nickname,
			v.OrderNo,
			v.SKU,
			strconv.Itoa(v.Amount),
			v.Status,
			v.Provider,
			v.CreatedAt.UTC().Format(time.RFC3339),
			delivered,
		}
		if err := writeCSVRow(w, rec); err != nil {
			return nil, fmt.Errorf("write csv row: %w", err)
		}
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if n > adminExportMaxRows {
		return nil, exportTooLarge(n)
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return nil, fmt.Errorf("flush csv: %w", err)
	}
	return buf.Bytes(), nil
}

// AdminRedeemUsageView 是兑换码使用记录的一行（2026-10-31 新一轮第 17 轮）。
type AdminRedeemUsageView struct {
	ID        int64          `json:"id"`
	Code      string         `json:"code"`
	UserID    int64          `json:"user_id"`
	Nickname  string         `json:"nickname"`
	Reward    map[string]int `json:"reward"`
	CreatedAt time.Time      `json:"created_at"`
}

// AdminListRedeemUsages 返回兑换码使用记录列表。
//
// 运营发放兑换码后，想知道「这个码被谁用了 / 某个玩家用了哪些码」，
// 此前没有任何后台入口（只能直接查库）。这里补上全局使用记录视图。
func (s *Service) AdminListRedeemUsages(ctx context.Context, limit, offset int, codeKeyword string, userID int64) ([]AdminRedeemUsageView, int64, error) {
	limit = clampLimit(limit, 50, 200)
	if offset < 0 {
		offset = 0
	}
	// 码模糊搜索 + 用户过滤（2026-10-31 新一轮第 23 轮）。
	kw, err := trimAdminKeyword(codeKeyword)
	if err != nil {
		return nil, 0, err
	}
	escaped := strings.NewReplacer(`\`, `\\`, `%`, `\%`, `_`, `\_`).Replace(kw)
	pattern := "%" + escaped + "%"
	// 列表查询的 $1/$2 是 limit/offset，筛选从 $3 起；
	// COUNT 查询没有 limit/offset，筛选映射到 $1/$2/$3。
	where := `($3 = '' OR rc.code ILIKE $4) AND ($5::bigint = 0 OR ru.user_id = $5)`
	countArgs := []any{kw, pattern, userID}
	listArgs := []any{limit, offset, kw, pattern, userID}
	countWhere := strings.NewReplacer(`$3`, `$1`, `$4`, `$2`, `$5`, `$3`).Replace(where)

	var total int64
	if err := s.pool.QueryRow(ctx, `SELECT COUNT(*) FROM redeem_usages ru JOIN redeem_codes rc ON rc.id = ru.code_id WHERE `+countWhere, countArgs...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin redeem usages count: %w", err)
	}
	rows, err := s.pool.Query(ctx, `
		SELECT ru.id, rc.code, ru.user_id, COALESCE(u.nickname, ''), rc.reward, ru.created_at
		FROM redeem_usages ru
		JOIN redeem_codes rc ON rc.id = ru.code_id
		LEFT JOIN users u ON u.id = ru.user_id
		WHERE `+where+`
		ORDER BY ru.id DESC LIMIT $1 OFFSET $2`, listArgs...)
	if err != nil {
		return nil, 0, fmt.Errorf("admin redeem usages: %w", err)
	}
	defer rows.Close()

	out := []AdminRedeemUsageView{}
	for rows.Next() {
		var v AdminRedeemUsageView
		var rewardRaw []byte
		if err := rows.Scan(&v.ID, &v.Code, &v.UserID, &v.Nickname, &rewardRaw, &v.CreatedAt); err != nil {
			return nil, 0, err
		}
		// fail-loud（AGENTS #11）：坏 reward 静默成空 map，运营看到的
		// 是「这个码没发东西」，会误判补偿流程。
		if err := json.Unmarshal(rewardRaw, &v.Reward); err != nil {
			return nil, 0, fmt.Errorf("unmarshal redeem usage reward: %w", err)
		}
		out = append(out, v)
	}
	return out, total, rows.Err()
}

// AdminExportRedeemUsages 导出兑换码使用记录为 CSV（2026-10-31 新一轮第 34 轮）。
//
// 运营核对补偿发放（哪个码被谁用了、发了什么）需要全量快照而不是分页。
// 过滤条件与列表一致（code_keyword / user_id），上限 100_000 行；
// UTF-8 BOM（Excel 中文兼容）。reward 转可读文本（`coin:100 gem:5`），
// 与兑换码导出格式一致。
func (s *Service) AdminExportRedeemUsages(ctx context.Context, codeKeyword string, userID int64) ([]byte, error) {
	kw, err := trimAdminKeyword(codeKeyword)
	if err != nil {
		return nil, err
	}
	escaped := strings.NewReplacer(`\`, `\\`, `%`, `\%`, `_`, `\_`).Replace(kw)
	pattern := "%" + escaped + "%"
	where := `($1 = '' OR rc.code ILIKE $2) AND ($3::bigint = 0 OR ru.user_id = $3)`
	rows, err := s.pool.Query(ctx, `
		SELECT ru.id, rc.code, ru.user_id, COALESCE(u.nickname, ''), rc.reward, ru.created_at
		FROM redeem_usages ru
		JOIN redeem_codes rc ON rc.id = ru.code_id
		LEFT JOIN users u ON u.id = ru.user_id
		WHERE `+where+`
		ORDER BY ru.id DESC LIMIT 100001`, kw, pattern, userID)
	if err != nil {
		return nil, fmt.Errorf("export redeem usages: %w", err)
	}
	defer rows.Close()

	buf := s.newExportBuffer()
	buf.WriteString("\xEF\xBB\xBF")
	w := csv.NewWriter(buf)
	header := []string{"id", "code", "user_id", "nickname", "reward", "created_at"}
	if err := w.Write(header); err != nil {
		return nil, fmt.Errorf("write csv header: %w", err)
	}

	n := 0
	for rows.Next() {
		n++
		var id, userID2 int64
		var code, nickname string
		var rewardRaw []byte
		var createdAt time.Time
		if err := rows.Scan(&id, &code, &userID2, &nickname, &rewardRaw, &createdAt); err != nil {
			return nil, fmt.Errorf("scan export redeem usage: %w", err)
		}
		reward := map[string]int{}
		if err := json.Unmarshal(rewardRaw, &reward); err != nil {
			return nil, fmt.Errorf("unmarshal export redeem usage reward: %w", err)
		}
		rec := []string{
			strconv.FormatInt(id, 10),
			code,
			strconv.FormatInt(userID2, 10),
			nickname,
			formatRewardText(reward),
			createdAt.UTC().Format(time.RFC3339),
		}
		if err := writeCSVRow(w, rec); err != nil {
			return nil, fmt.Errorf("write csv row: %w", err)
		}
	}
	// 同上：迭代中途断连不查 rows.Err() 就是静默截断的 CSV 报成功。
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("iterate export redeem usages: %w", err)
	}
	if n > adminExportMaxRows {
		return nil, exportTooLarge(n)
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return nil, fmt.Errorf("flush csv: %w", err)
	}
	return buf.Bytes(), nil
}

// AdminEconomy 返回经济流水与商城配置。
func (s *Service) AdminEconomy(ctx context.Context) (AdminEconomyResp, error) {
	// 2026-10-31（新一轮第 28 轮）：wallet_flows 是全游戏增长最快的表，
	// 每次打开经济页都做全表聚合是浪费。TTL 缓存（config.EconomyCacheTTL，
	// 0 = 关闭），错误不缓存。
	//
	// R66 审计：出参含 map（Flows/Shop）。本函数返回的仍是缓存对象，
	// **消费方必须像 handler 那样先 NormalizeNilSlices（深拷贝）再改写**；
	// R64 的 fatal 正是缺了这一步。此处不再复制一次：handler 已做，
	// 多复制一份 50 行流水在每次刷新上都是白花。
	return s.economyCache.getOrLoad(ctx, time.Now(), s.Cfg().EconomyCacheTTL, func(ctx context.Context) (AdminEconomyResp, error) {
		return s.adminEconomyUncached(ctx)
	})
}

func (s *Service) adminEconomyUncached(ctx context.Context) (AdminEconomyResp, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT reason, currency, COUNT(*), COALESCE(SUM(delta), 0)
		FROM wallet_flows GROUP BY reason, currency ORDER BY COUNT(*) DESC LIMIT 50`)
	if err != nil {
		return AdminEconomyResp{}, fmt.Errorf("admin economy flows: %w", err)
	}
	defer rows.Close()
	flows := []AdminEconomyFlowView{}
	for rows.Next() {
		var reason, currency string
		var count, delta int64
		if err := rows.Scan(&reason, &currency, &count, &delta); err != nil {
			return AdminEconomyResp{}, err
		}
		flows = append(flows, AdminEconomyFlowView{
			Reason: reason, Currency: currency, Count: count, Delta: delta,
		})
	}
	if err := rows.Err(); err != nil {
		return AdminEconomyResp{}, err
	}

	srows, err := s.pool.Query(ctx,
		`SELECT id, code, name, category, price, payload, limit_per_day, sort_order, enabled
		 FROM shop_items ORDER BY sort_order`)
	if err != nil {
		return AdminEconomyResp{}, fmt.Errorf("admin shop: %w", err)
	}
	defer srows.Close()
	shop := []AdminShopItemView{}
	for srows.Next() {
		var id, limit, sort int
		var code, name, category string
		var priceRaw, payloadRaw []byte
		var enabled bool
		if err := srows.Scan(&id, &code, &name, &category, &priceRaw, &payloadRaw,
			&limit, &sort, &enabled); err != nil {
			return AdminEconomyResp{}, err
		}
		var price, payload map[string]int
		// fail-loud, same rule as LoadShop.
		if err := json.Unmarshal(priceRaw, &price); err != nil {
			return AdminEconomyResp{}, fmt.Errorf("admin economy: shop price is invalid jsonb: %w", err)
		}
		if err := json.Unmarshal(payloadRaw, &payload); err != nil {
			return AdminEconomyResp{}, fmt.Errorf("admin economy: shop payload is invalid jsonb: %w", err)
		}
		shop = append(shop, AdminShopItemView{
			ID: id, Code: code, Name: name, Category: category,
			Price: price, Payload: payload, LimitPerDay: limit,
			SortOrder: sort, Enabled: enabled,
		})
	}
	return AdminEconomyResp{Flows: flows, Shop: shop}, srows.Err()
}

// AdminUpdateShopItem 更新商城配置。
//
// # 第 113 轮：**整单拒绝 + price/payload 形状校验**（第 107 轮的同族缺陷）
//
// 修前的两个缺陷：
//
//  1. 部分生效 + 成功回执：每个 case 都是 `if ok { set }`，
//     混合 patch（一个合法键 + 一个非法键）返回 200，
//     合法的写进去、非法的被静默丢弃。运营以为都改过了。
//
//  2. price/payload 只判「json.Marshal 成不成功」：
//     一个标量 `100`、字符串 `"abc"`、数组 `[1,2]` 都能塞进 jsonb。
//     而玩家侧 `Buy` 读它们是 `json.Unmarshal(..., &map[string]int)`——
//     一旦写进标量，该商品**购买链路永久 500**，且没有任何报错在写入时出现。
//
// 所以判据必须落在**形状**上（和「能不能序列化」无关）：
// price/payload 必须是「已知货币 → 非负整数」的对象。
//
// R46：商城配置与审计同一事务。价格/每日限购/上下架直接决定玩家花多少、
// 能买几次；审计此前在 handler 提交后补写、失败只打日志 —— 一次调价可以
// 生效而没有任何操作记录。
func (s *Service) AdminUpdateShopItem(ctx context.Context, id int64, patch map[string]any,
	audit ...AdminAuditCtx) (AdminShopUpdateResp, error) {
	fields := []string{}
	args := []any{id}
	set := func(col string, v any) {
		args = append(args, v)
		fields = append(fields, fmt.Sprintf("%s = $%d", col, len(args)))
	}
	var rejected []string
	reject := func(key, why string) {
		rejected = append(rejected, fmt.Sprintf("%s（%s）", key, why))
	}
	for key, val := range patch {
		switch key {
		case "name":
			v, ok := val.(string)
			if !ok || v == "" {
				reject(key, "必须是非空字符串")
				continue
			}
			set("name", v)
		case "price", "payload":
			m, ok := toIntMap(val)
			if !ok {
				reject(key, "必须是「货币:非负整数」的对象，不能是标量/数组")
				continue
			}
			for k := range m {
				// #675：price 只能是可扣减货币/道具；payload 额外允许 gem_instance / equipment_<id>。
				allowed := redeemRewardCurrencyOK(k)
				if key == "payload" {
					allowed = allowed || k == gemInstanceKey || isEquipmentPayloadKey(k)
				}
				if !allowed {
					reject(key, "未知货币 "+k+"（拼错会静默坏掉玩家购买）")
					m = nil
					break
				}
			}
			if m == nil {
				continue
			}
			// #676：付费商品必须有至少一个正数可发放 payload；空/全零会扣款但不发货。
			if key == "payload" {
				hasPositive := false
				for _, v := range m {
					if v > 0 {
						hasPositive = true
						break
					}
				}
				pricePositive := false
				if rawPrice, hasPrice := patch["price"]; hasPrice {
					if pm, ok := toIntMap(rawPrice); ok {
						for _, v := range pm {
							if v > 0 {
								pricePositive = true
								break
							}
						}
					}
				} else {
					var priceRaw []byte
					if err := s.pool.QueryRow(ctx, `SELECT price FROM shop_items WHERE id = $1`, id).Scan(&priceRaw); err == nil {
						var pm map[string]int
						if json.Unmarshal(priceRaw, &pm) == nil {
							for _, v := range pm {
								if v > 0 {
									pricePositive = true
									break
								}
							}
						}
					}
				}
				if pricePositive && !hasPositive {
					reject(key, "付费商品必须至少包含一个数量>0的可发放奖励")
					continue
				}
			}
			raw, err := json.Marshal(m)
			if err != nil {
				reject(key, "无法序列化")
				continue
			}
			set(key, raw)
		case "limit_per_day":
			v, ok := adminIntField(val)
			if !ok || v < 0 {
				reject(key, "必须是非负整数")
				continue
			}
			// shop_items.limit_per_day 是 INTEGER：越界会变成编码错误的 500。
			if v > 1<<31-1 {
				reject(key, "超出 INTEGER 上限（2147483647）")
				continue
			}
			set("limit_per_day", v)
		case "sort_order":
			v, ok := adminIntField(val)
			if !ok {
				reject(key, "必须是整数")
				continue
			}
			// shop_items.sort_order 是 INTEGER（可为负）。
			if v < -(1<<31) || v > 1<<31-1 {
				reject(key, "超出 INTEGER 范围（-2147483648..2147483647）")
				continue
			}
			set("sort_order", v)
		case "enabled":
			v, ok := val.(bool)
			if !ok {
				reject(key, "必须是布尔值")
				continue
			}
			set("enabled", v)
		default:
			// 未知键必须报错 —— 后台旧 UI 发 `limit`（正确键是 limit_per_day）
			// 时会被静默吞掉、整单「没有可更新的字段」400，运营不知道键名错了。
			reject(key, "不在可更新字段白名单里")
		}
	}
	if len(rejected) > 0 {
		sort.Strings(rejected)
		return AdminShopUpdateResp{}, fmt.Errorf("%w: these fields were rejected, nothing was written: %s",
			ErrBadInput, strings.Join(rejected, ", "))
	}
	if len(fields) == 0 {
		return AdminShopUpdateResp{}, fmt.Errorf("%w: no updatable fields", ErrBadInput)
	}
	sql := fmt.Sprintf(`UPDATE shop_items SET %s, updated_at = now() WHERE id = $1`, joinComma(fields))
	if err := s.DB.Tx(ctx, func(tx txType) error {
		// R75：审计记「改前」——只抽 patch 触及字段的旧值。
		before, berr := auditRowSnapshot(ctx, tx, "shop_items", id, patchKeySet(patch))
		if berr != nil {
			if errors.Is(berr, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 商品 %d 不存在", ErrNotFound, id)
			}
			return fmt.Errorf("update shop item: read before snapshot: %w", berr)
		}
		if _, err := tx.Exec(ctx, sql, args...); err != nil {
			return fmt.Errorf("update shop item: %w", err)
		}
		if len(audit) > 0 {
			return s.AuditTx(ctx, tx, audit[0], "update_shop_item",
				strconv.FormatInt(id, 10), map[string]any{"before": before, "patch": patch})
		}
		return nil
	}); err != nil {
		return AdminShopUpdateResp{}, err
	}
	// 商品写后必须失效两处读缓存，否则后台重拉与玩家商城仍见旧商品，
	// 而 Buy 实时按新价扣钱，造成显示价与实付价不一致。
	s.shopCache.flush()
	s.economyCache.flush()
	return AdminShopUpdateResp{ID: id, Updated: fields}, nil
}

// AdminReorderShopItems 原子重排同一分类内的商品顺序（t68）。
//
// # 为什么需要它
//
// 后台此前的「上移/下移」是两次独立的 `PUT /admin/shop/:id`：
// 两次交换 `sort_order`，第二次失败时两件商品会拿到相同的值，
// 顺序错乱且没有回执说明只生效了一半。单条端点仍然保留兼容。
//
// # 语义
//
//   - ids 是新顺序，必须非空、无重复、全为同一分类；
//   - 一次事务内 `FOR UPDATE` 锁行（按 id 排序加锁，避免并发重排互锁成死锁），
//     任一行不存在 → ErrNotFound，分类不一致 → ErrBadInput，整体回滚；
//   - 只把**这一组自己的** sort_order 值按新顺序重新分配，
//     不改变其它分类行的全局位置；
//   - 审计与业务写入同一事务（无审计即无操作），成功后失效商城读缓存。
func (s *Service) AdminReorderShopItems(ctx context.Context, ids []int64, audit ...AdminAuditCtx) (AdminShopReorderResp, error) {
	if len(ids) == 0 {
		return AdminShopReorderResp{}, fmt.Errorf("%w: ids 不能为空", ErrBadInput)
	}
	if len(ids) > 500 {
		return AdminShopReorderResp{}, fmt.Errorf("%w: 一次最多重排 500 件商品", ErrBadInput)
	}
	seen := make(map[int64]bool, len(ids))
	for _, id := range ids {
		if id <= 0 {
			return AdminShopReorderResp{}, fmt.Errorf("%w: 商品 id 必须是正整数（%d）", ErrBadInput, id)
		}
		if seen[id] {
			return AdminShopReorderResp{}, fmt.Errorf("%w: 商品 %d 重复出现", ErrBadInput, id)
		}
		seen[id] = true
	}

	var resp AdminShopReorderResp
	err := s.DB.Tx(ctx, func(tx txType) error {
		// 固定按 id 加锁：两个并发重排若各按请求顺序锁行会互相等待成死锁，
		// 固定锁序后它们只会排队。
		rows, err := tx.Query(ctx,
			`SELECT id, category, sort_order FROM shop_items WHERE id = ANY($1) ORDER BY id FOR UPDATE`, ids)
		if err != nil {
			return fmt.Errorf("reorder shop: lock rows: %w", err)
		}
		type locked struct {
			category string
			sort     int
		}
		found := make(map[int64]locked, len(ids))
		for rows.Next() {
			var id int64
			var l locked
			if err := rows.Scan(&id, &l.category, &l.sort); err != nil {
				rows.Close()
				return fmt.Errorf("reorder shop: scan row: %w", err)
			}
			found[id] = l
		}
		rows.Close()
		if err := rows.Err(); err != nil {
			return fmt.Errorf("reorder shop: read rows: %w", err)
		}

		var missing []int64
		category := ""
		hasCategory := false
		for _, id := range ids {
			l, ok := found[id]
			if !ok {
				missing = append(missing, id)
				continue
			}
			// category 的空串是**合法数据值**（列 NOT NULL、无 CHECK），不能当
			// 「还没读到」的哨兵：否则 [空分类商品, currency 商品] 会绕过同分类校验。
			if !hasCategory {
				category, hasCategory = l.category, true
			} else if l.category != category {
				return fmt.Errorf("%w: 商品 %d 属于分类 %q，与 %q 不同；一次只能重排同一分类",
					ErrBadInput, id, l.category, category)
			}
		}
		if len(missing) > 0 {
			return fmt.Errorf("%w: 商品不存在：%v", ErrNotFound, missing)
		}

		sorted := make([]int, 0, len(ids))
		before := make(map[string]int, len(ids))
		for _, id := range ids {
			sorted = append(sorted, found[id].sort)
			before[strconv.FormatInt(id, 10)] = found[id].sort
		}
		sort.Ints(sorted)
		after := make(map[string]int, len(ids))
		for i, id := range ids {
			after[strconv.FormatInt(id, 10)] = sorted[i]
			if _, err := tx.Exec(ctx,
				`UPDATE shop_items SET sort_order = $2, updated_at = now() WHERE id = $1`, id, sorted[i]); err != nil {
				return fmt.Errorf("reorder shop: update %d: %w", id, err)
			}
		}
		if len(audit) > 0 {
			if err := s.AuditTx(ctx, tx, audit[0], "reorder_shop_items", category,
				map[string]any{"before": before, "after": after}); err != nil {
				return err
			}
		}
		resp = AdminShopReorderResp{Category: category, IDs: append([]int64(nil), ids...), SortOrders: sorted}
		return nil
	})
	if err != nil {
		return AdminShopReorderResp{}, err
	}
	// 与 AdminUpdateShopItem 同理：后台重拉与玩家商城都必须立刻看到新顺序。
	s.shopCache.flush()
	s.economyCache.flush()
	return resp, nil
}

// toIntMap 把 JSON 值转成 map[string]int。
// 合法输入只有两种形状：map[string]int（Go 直调）或
// map[string]any（JSON 反序列化，值是 float64），且每个值都是非负整数。
func toIntMap(val any) (map[string]int, bool) {
	switch m := val.(type) {
	case map[string]int:
		for _, v := range m {
			if v < 0 {
				return nil, false
			}
		}
		return m, true
	case map[string]any:
		out := make(map[string]int, len(m))
		for k, v := range m {
			n, ok := adminIntField(v)
			if !ok || n < 0 {
				return nil, false
			}
			out[k] = int(n)
		}
		return out, true
	}
	return nil, false
}

// validWalletCurrency 报告某货币名是否在「货币全集」内
// （walletColumns 的 4 列 ∪ walletTokens 的 3 个道具）。
func validWalletCurrency(k string) bool {
	if _, ok := walletColumns[k]; ok {
		return true
	}
	if isWalletToken(k) {
		return true
	}
	// ⚠️ 2026-10-21（二轮审计 P2）：`equipment_<id>` 也是合法的 payload 键。
	//
	// 此前这里不认它 → `PUT /admin/shop/:id {"payload":{"equipment_5":1}}` 被 400 拒，
	// 于是**后台改不了、删不掉**种子造出来的装备商品（读写不对称：
	// 种子能造，后台不能改）。
	//
	// 判定引用生产代码的谓词（`isEquipmentPayloadKey`），别把前缀抄一遍。
	return isEquipmentPayloadKey(k)
}

// redeemRewardCurrencyOK 报告某个奖励键能否被**兑换发奖路径**真正发放。
//
// ⚠️ 不能复用 validWalletCurrency：后者还认 `equipment_<id>` 这类道具 payload
// 键（商城发货时合法），而兑换码走 `grantWallet`，它只认 walletColumns ∪
// walletTokens。用宽白名单校验等于没校验 —— 建码成功、每个玩家兑换时才 400。
func redeemRewardCurrencyOK(k string) bool {
	if _, ok := walletColumns[k]; ok {
		return true
	}
	return isWalletToken(k)
}

// validateRedeemReward 校验兑换码奖励键与数量，非法输入直接 ErrBadInput（HTTP 400）。
func validateRedeemReward(reward map[string]int) error {
	for k, v := range reward {
		if !redeemRewardCurrencyOK(k) {
			return fmt.Errorf("%w: 未知货币 %q", ErrBadInput, k)
		}
		// R281：数量必须为正整数。负数量码一旦被兑换，玩家侧走 grantWallet
		// 的扣减分支（WHERE col >= -delta）会被静默倒扣货币/道具；0 无意义。
		// HTTP handler 直接收 map[string]int，前端 parseReward 的非负正则
		// 不构成服务端防线，必须在这里统一拦住。
		if v <= 0 {
			return fmt.Errorf("%w: 奖励 %q 数量必须为正整数，实际 %d", ErrBadInput, k, v)
		}
	}
	return nil
}

// AdminListAnnouncements 返回公告。
//
// published / dateFrom / dateTo 均为可选筛选（2026-10-31 新一轮第 21 轮）：
// published 三态（nil=不限）、日期按 created_at（开区间）。
func (s *Service) AdminListAnnouncements(ctx context.Context, limit, offset int, published *bool, dateFrom, dateTo *time.Time) ([]AdminAnnouncementView, int64, error) {
	// ⚠️ R20：limit 夹取必须发生在 **listArgs 构建之前**。
	// 改前夹取在 COUNT 之后，listArgs 里仍是原始值：`limit=0` 原样进 SQL
	// 变成「返回零行」，`limit=999999` 原样进 SQL 变成全表扫描 —— 夹取是死代码。
	limit = clampLimit(limit, 50, 500)
	// ⚠️ 2026-10-21（二轮审计 P2）：负 offset 必须夹到 0 ——
	// 否则 PostgreSQL 报 `OFFSET must not be negative` → 整页 500。
	if offset < 0 {
		offset = 0
	}
	// ⚠️ 2026-10-21（二轮审计 P2-6）：`total` 必须是**全量行数**，
	// 不是当前页的条数 —— 前端要拿它算页数。
	// 筛选条件（2026-10-31 新一轮第 21 轮）。
	// 列表查询的 $1/$2 是 limit/offset，筛选从 $3 起；
	// COUNT 查询没有 limit/offset，筛选映射到 $1/$2/$3。
	where := `($3::boolean IS NULL OR published = $3)
	          AND ($4::timestamptz IS NULL OR created_at >= $4)
	          AND ($5::timestamptz IS NULL OR created_at < $5)`
	countArgs := []any{published, dateFrom, dateTo}
	listArgs := []any{limit, offset, published, dateFrom, dateTo}
	countWhere := strings.NewReplacer(`$3`, `$1`, `$4`, `$2`, `$5`, `$3`).Replace(where)

	var total int64
	if err := s.pool.QueryRow(ctx, `SELECT COUNT(*) FROM announcements WHERE `+countWhere, countArgs...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin announcements count: %w", err)
	}
	// ⚠️ 2026-10-21：`limit=0` 在 SQL 里是「**返回零行**」（不是「不限」），
	// `limit=999999` 则是全表扫描 —— 夹取已在函数入口完成（R20）。
	rows, err := s.pool.Query(ctx,
		`SELECT id, title, body, published, published_at, created_at FROM announcements WHERE `+where+` ORDER BY id DESC LIMIT $1 OFFSET $2`, listArgs...)
	if err != nil {
		return nil, 0, err
	}
	defer rows.Close()
	var out []AdminAnnouncementView
	for rows.Next() {
		var id int
		var title, body string
		var published bool
		var publishedAt, createdAt *time.Time
		if err := rows.Scan(&id, &title, &body, &published, &publishedAt, &createdAt); err != nil {
			return nil, 0, err
		}
		out = append(out, AdminAnnouncementView{
			ID: id, Title: title, Body: body, Published: published,
			PublishedAt: publishedAt, CreatedAt: createdAt,
		})
	}
	return out, total, rows.Err()
}

// AdminCreateAnnouncement 创建公告。
func (s *Service) AdminCreateAnnouncement(ctx context.Context, title, body string, published bool, audit ...AdminAuditCtx) (AdminAnnouncementView, error) {
	if title == "" || body == "" {
		return AdminAnnouncementView{}, fmt.Errorf("%w: 标题与正文不能为空", ErrBadInput)
	}
	var at *time.Time
	if published {
		now := time.Now()
		at = &now
	}
	// R39：公告发布与「谁发布的」审计同一事务；审计写不进去就不发布。
	var auditCtx *AdminAuditCtx
	if len(audit) > 0 {
		auditCtx = &audit[0]
	}
	var created AdminAnnouncementView
	err := s.DB.Tx(ctx, func(tx txType) error {
		var txErr error
		created, txErr = s.createAnnouncementTx(ctx, tx, title, body, published, at, auditCtx)
		return txErr
	})
	if err != nil {
		return AdminAnnouncementView{}, err
	}
	// 玩家端缓存立即失效（2026-11-01 新一轮第 59 轮）：
	// 运营发布/更新/撤回公告后，玩家端不再等 TTL 才看到新内容。
	s.announcementsCache.flush()
	return created, nil
}

// createAnnouncementTx 是 AdminCreateAnnouncement 的事务内部分（R86 抽出，
// 幂等键版本在同一事务里复用）。
//
// ⚠️ R132（审计实证）：返回值必须**从 INSERT 读回**，不能拿入参拼。
// 改前构造的 `AdminAnnouncementView` 只填了 id/title/body/published/published_at，
// `created_at` 一个字段都没写 → 创建响应里是 `null`（列表/详情却有值），
// 运营刚发完公告就看到「创建时间空」。另外 `published_at` 回显的是 Go 的
// `time.Now()`（纳秒），而 PostgreSQL 只存到微秒 —— 创建响应与随后读回
// 差一个亚微秒尾巴，与「写后必读」逐字段相等的要求不符。
func (s *Service) createAnnouncementTx(ctx context.Context, tx pgx.Tx,
	title, body string, published bool, at *time.Time, auditCtx *AdminAuditCtx) (AdminAnnouncementView, error) {
	var v AdminAnnouncementView
	var createdAt time.Time
	var publishedAt *time.Time
	if err := tx.QueryRow(ctx,
		`INSERT INTO announcements (title, body, published, published_at)
		 VALUES ($1,$2,$3,$4)
		 RETURNING id, created_at, published_at`,
		title, body, published, at).Scan(&v.ID, &createdAt, &publishedAt); err != nil {
		return AdminAnnouncementView{}, fmt.Errorf("create announcement: %w", err)
	}
	v.Title, v.Body, v.Published = title, body, published
	v.CreatedAt = &createdAt
	v.PublishedAt = publishedAt
	if auditCtx != nil {
		if err := s.AuditTx(ctx, tx, *auditCtx, "create_announcement", title, nil); err != nil {
			return AdminAnnouncementView{}, err
		}
	}
	return v, nil
}

// AdminCreateAnnouncementIdem 是公告创建的幂等键版本（R86）。
func (s *Service) AdminCreateAnnouncementIdem(ctx context.Context,
	title, body string, published bool, key, reqHash string, audit AdminAuditCtx) (bodyBytes []byte, replayed bool, err error) {
	if title == "" || body == "" {
		return nil, false, fmt.Errorf("%w: 标题与正文不能为空", ErrBadInput)
	}
	var at *time.Time
	if published {
		now := time.Now()
		at = &now
	}
	// 键空间按管理员隔离（理由见 AdminGrantCurrencyIdem）。
	out, replayed, err := s.RunIdempotent(ctx,
		fmt.Sprintf("admin.announcements.create:%d", audit.AdminID), key, reqHash,
		func(tx pgx.Tx) (any, error) {
			created, err := s.createAnnouncementTx(ctx, tx, title, body, published, at, &audit)
			if err != nil {
				return nil, err
			}
			return AdminAnnouncementResp{Item: created}, nil
		})
	if err != nil {
		return nil, false, err
	}
	if !replayed {
		// 只有真的创建了才需要让玩家端立刻可见；重放没有新公告。
		s.announcementsCache.flush()
	}
	return out, replayed, nil
}

// AdminUpdateAnnouncement 更新公告（2026-10-31 实质优化第 23 轮）。
//
// 此前公告只有创建/列表，发错内容无法修改、发错发布状态无法撤回。
// 语义：
//   - 草稿首次发布时设置 `published_at`（若为空）；
//   - 撤回（published true→false）**保留** `published_at` —— 重新发布时
//     已存在的时间戳不变（发布时间是历史事实，不应被反复改写）。
func (s *Service) AdminUpdateAnnouncement(ctx context.Context, id int, title, body string, published bool, audit ...AdminAuditCtx) (AdminAnnouncementView, error) {
	if title == "" || body == "" {
		return AdminAnnouncementView{}, fmt.Errorf("%w: 标题与正文不能为空", ErrBadInput)
	}
	var v AdminAnnouncementView
	var publishedAt, createdAt *time.Time
	// R39：更新与审计同一事务。改错内容/撤回是运营高频动作，
	// 「内容变了但没人知道是谁改的」同样是无法追溯的事故。
	err := s.DB.Tx(ctx, func(tx txType) error {
		// R75：审计记 before/after（公告三字段体积都很小，全记）。
		before, berr := auditRowSnapshot(ctx, tx, "announcements", id,
			map[string]bool{"title": true, "body": true, "published": true})
		if berr != nil {
			if errors.Is(berr, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 公告 %d 不存在", ErrNotFound, id)
			}
			return fmt.Errorf("snapshot announcement before update: %w", berr)
		}
		// 首次发布：published_at 为空才补 now()；已发布的历史时间戳不动。
		row := tx.QueryRow(ctx,
			`UPDATE announcements
			 SET title = $2, body = $3, published = $4,
			     published_at = CASE WHEN $4 AND published_at IS NULL THEN now() ELSE published_at END
			 WHERE id = $1
			 RETURNING id, title, body, published, published_at, created_at`,
			id, title, body, published)
		if err := row.Scan(&v.ID, &v.Title, &v.Body, &v.Published, &publishedAt, &createdAt); err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 公告 %d 不存在", ErrNotFound, id)
			}
			return fmt.Errorf("update announcement: %w", err)
		}
		if len(audit) > 0 {
			if err := s.AuditTx(ctx, tx, audit[0], "update_announcement", strconv.Itoa(id),
				map[string]any{
					"before": before,
					"after":  map[string]any{"title": title, "body": body, "published": published},
				}); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return AdminAnnouncementView{}, err
	}
	v.PublishedAt = publishedAt
	v.CreatedAt = createdAt
	// 玩家端缓存立即失效（2026-11-01 新一轮第 59 轮）。
	s.announcementsCache.flush()
	return v, nil
}

// AdminDeleteAnnouncement 删除公告（2026-10-31 实质优化第 23 轮）。
//
// 玩家端公告列表有缓存（见 announcementsCache）。删除后**立即失效**
// 缓存（2026-11-01 新一轮第 59 轮）—— 撤回违规公告时玩家端秒级消失，
// 不再等 TTL。
func (s *Service) AdminDeleteAnnouncement(ctx context.Context, id int, audit ...AdminAuditCtx) error {
	// R39：删除与审计同一事务。撤回违规公告是止损动作，
	// 但「谁删的、删了哪一条」不能因为没有审计而消失。
	err := s.DB.Tx(ctx, func(tx txType) error {
		// R75：删除不可逆，审计是这条公告的唯一遗迹 —— 记全量 before。
		before, berr := auditRowSnapshot(ctx, tx, "announcements", id, nil)
		if berr != nil {
			if errors.Is(berr, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 公告 %d 不存在", ErrNotFound, id)
			}
			return fmt.Errorf("snapshot announcement before delete: %w", berr)
		}
		ct, err := tx.Exec(ctx, `DELETE FROM announcements WHERE id = $1`, id)
		if err != nil {
			return fmt.Errorf("delete announcement: %w", err)
		}
		if ct.RowsAffected() == 0 {
			return fmt.Errorf("%w: 公告 %d 不存在", ErrNotFound, id)
		}
		if len(audit) > 0 {
			if err := s.AuditTx(ctx, tx, audit[0], "delete_announcement", strconv.Itoa(id),
				map[string]any{"before": before}); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return err
	}
	s.announcementsCache.flush()
	return nil
}

// AdminListRedeemCodes 返回兑换码。
//
// keyword / enabled / expired 均为可选筛选（2026-10-31 新一轮第 20 轮）：
// keyword 模糊匹配码（`%`/`_`/`\` 转义为字面量）、enabled 三态（nil=不限）、
// expired=true 只看已过期（expires_at 非空且早于 now）。
func (s *Service) AdminListRedeemCodes(ctx context.Context, limit, offset int, keyword string, enabled *bool, expired *bool) ([]AdminRedeemCodeView, int64, error) {
	// ⚠️ R20：limit 夹取必须在 listArgs 构建之前（同 AdminListAnnouncements：
	// 夹在 COUNT 之后对已构建的参数无效，`limit=0` → 零行、`limit=999999` → 全表）。
	limit = clampLimit(limit, 50, 500)
	// ⚠️ 2026-10-21（二轮审计 P2）：负 offset 必须夹到 0 ——
	// 否则 PostgreSQL 报 `OFFSET must not be negative` → 整页 500。
	if offset < 0 {
		offset = 0
	}
	// ⚠️ 2026-10-21（二轮审计 P2-6）：`total` 必须是**全量行数**，
	// 不是当前页的条数 —— 前端要拿它算页数。
	// 筛选条件（2026-10-31 新一轮第 20 轮）。
	// 列表查询的 $1/$2 是 limit/offset，筛选从 $3 起；
	// COUNT 查询没有 limit/offset，筛选映射到 $1/$2/$3。
	kw, err := trimAdminKeyword(keyword)
	if err != nil {
		return nil, 0, err
	}
	escaped := strings.NewReplacer(`\`, `\\`, `%`, `\%`, `_`, `\_`).Replace(kw)
	pattern := "%" + escaped + "%"
	where := `($3 = '' OR code ILIKE $4)`
	countArgs := []any{kw, pattern}
	listArgs := []any{limit, offset, kw, pattern}
	if enabled != nil {
		where += ` AND enabled = $5`
		countArgs = append(countArgs, *enabled)
		listArgs = append(listArgs, *enabled)
	}
	if expired != nil {
		if *expired {
			where += ` AND expires_at IS NOT NULL AND expires_at < now()`
		} else {
			where += ` AND (expires_at IS NULL OR expires_at >= now())`
		}
	}
	countWhere := strings.NewReplacer(`$3`, `$1`, `$4`, `$2`, `$5`, `$3`).Replace(where)

	var total int64
	if err := s.pool.QueryRow(ctx, `SELECT COUNT(*) FROM redeem_codes WHERE `+countWhere, countArgs...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin redeem_codes count: %w", err)
	}
	// ⚠️ 2026-10-21：`limit=0` 在 SQL 里是「**返回零行**」（不是「不限」），
	// `limit=999999` 则是全表扫描 —— 夹取已在函数入口完成（R20）。
	// ⚠️ fail-loud 的取舍（2026-10-21 二轮审计 P2 复核后确认是**有意设计**）：
	// 坏 jsonb 会让**整页** 500 —— 一行坏数据挡住了另外 49 行好数据。
	//
	// 但这是**故意的**：第 149 轮的 fail-loud 清扫要求这些方法对坏
	// jsonb **报错**（`failloud_sweep_test.go` 在守），反面是「静默显示成空」——
	// 那正是本仓库反复要消灭的那类缺陷。
	//
	// 而 500 只回一句通用文案也是**有意的安全姿态**（不泄漏 DB 报错 / SQL 片段），
	// 具体是哪一行坏，进服务端日志（见 httpapi/middleware.go 的 failErr）。
	//
	// 写在这里是为了让下一次审计**不要**再把它当新问题报一遍。
	// 要改它 = 改一个有测试守卫的**刻意决定**，那是产品决策，不是修 bug。
	rows, err := s.pool.Query(ctx,
		`SELECT id, code, reward, max_uses, used_count, expires_at, enabled FROM redeem_codes WHERE `+where+` ORDER BY id LIMIT $1 OFFSET $2`, listArgs...)
	if err != nil {
		return nil, 0, err
	}
	defer rows.Close()
	var out []AdminRedeemCodeView
	for rows.Next() {
		var id, maxUses, used int
		var code string
		var rewardRaw []byte
		var expires *time.Time
		var enabled bool
		if err := rows.Scan(&id, &code, &rewardRaw, &maxUses, &used, &expires, &enabled); err != nil {
			return nil, 0, err
		}
		var reward map[string]int
		// fail-loud: a broken reward map would otherwise read as "this code
		// grants nothing".
		if err := json.Unmarshal(rewardRaw, &reward); err != nil {
			return nil, 0, fmt.Errorf("admin redeem codes: code %s has invalid reward jsonb: %w", code, err)
		}
		out = append(out, AdminRedeemCodeView{
			ID: id, Code: code, Reward: reward, MaxUses: maxUses,
			UsedCount: used, ExpiresAt: expires, Enabled: enabled,
		})
	}
	return out, total, rows.Err()
}

// AdminCreateRedeemCode 创建兑换码。
//
// expiresAt 为 nil = 永久有效。
// ⚠️ 第 110 轮：这个参数此前在 handler 层就被丢掉了——
// UI 有「过期时间」输入框、handler 也解析了 `expires_at`，
// 却从不传进来，INSERT 也不写这一列。
// 运营设的过期时间静默丢失，兑换码永久有效（可被无限期转卖滥用）。
// 兑换路径本就认 `expires_at`（economy.go 的 Redeem SQL：
// `expires_at IS NULL OR expires_at > now()`），只差创建端不写库。
func (s *Service) AdminCreateRedeemCode(ctx context.Context, code string, reward map[string]int, maxUses int, expiresAt *time.Time, audit ...AdminAuditCtx) (AdminRedeemCodeView, error) {
	// F3-1（t212）：建码必须与兑换侧同一套规范化（domain.NormalizeRedeemCode），
	// 否则落库的码玩家永远兑不到：兑换是精确匹配（Redeem 的 `WHERE code = $1`），
	// "  ABC  " 匹配不到 "ABC"；>64 字符的码则被兑换入口直接 400。
	// 超长/纯空白在这里明确拒绝，不静默截断或改写成别的码。
	code, err := domain.NormalizeRedeemCode(code)
	if err != nil {
		return AdminRedeemCodeView{}, fmt.Errorf("%w: %v", ErrBadInput, err)
	}
	// ⚠️ R132（审计实证）：奖励键必须与**发奖路径**同一白名单。
	// 改前这里完全不校验，`{"diamond": 1}` 也能建码成功；玩家兑换时
	// grantWallet 才报「未知货币 diamond」，运营看到的是一批没人能兑的码。
	if err := validateRedeemReward(reward); err != nil {
		return AdminRedeemCodeView{}, err
	}
	raw, err := json.Marshal(reward)
	if err != nil {
		return AdminRedeemCodeView{}, err
	}
	var id int
	// ⚠️ R133（时间字段写后必读）：`expires_at` 必须从 INSERT 读回。
	// 入参是 Go 的 time.Time（纳秒），PostgreSQL 落库只到微秒 ——
	// 直接回显入参，建码响应与库里/列表读回的值在亚微秒上不相等。
	var storedExpiresAt *time.Time
	// R34：码与「生成了这个码」的审计必须同生同死。改前业务 INSERT 先
	// autocommit，handler 再补审计（失败只打日志）——审计缺了也没人知道。
	// 传入 audit 时（HTTP 路径）同事务；测试/内部调用不传时行为不变。
	err = s.DB.Tx(ctx, func(tx txType) error {
		if err := tx.QueryRow(ctx,
			`INSERT INTO redeem_codes (code, reward, max_uses, expires_at)
			 VALUES ($1,$2,$3,$4) RETURNING id, expires_at`,
			code, raw, maxUses, expiresAt).Scan(&id, &storedExpiresAt); err != nil {
			// R27：撞 `redeem_codes_code_key` 唯一约束（23505）是运营输入问题，
			// 不是服务故障。改前这里被包成普通 error，HTTP 层统一 500
			// 「服务内部错误」，运营看到的是"系统坏了"而不是"这个码已存在"。
			if isUniqueViolation(err) {
				return fmt.Errorf("%w: 兑换码 %q 已存在", ErrBadInput, code)
			}
			return fmt.Errorf("create redeem code: %w", err)
		}
		if len(audit) > 0 {
			return s.AuditTx(ctx, tx, audit[0], "create_redeem_code", code, map[string]any{
				"count": 1, "reward": reward, "max_uses": maxUses, "expires_at": expiresAt,
			})
		}
		return nil
	})
	if err != nil {
		return AdminRedeemCodeView{}, err
	}
	return AdminRedeemCodeView{
		ID: id, Code: code, Reward: reward, MaxUses: maxUses, ExpiresAt: storedExpiresAt,
		// ⚠️ 2026-10-31（实质优化第 24 轮）：此前漏填 Enabled，
		// 前端「状态」列把新码显示成「停用」（表里实际是启用）。
		Enabled: true,
	}, nil
}

// redeemCodeAlphabet 是批量生成的码字符集（避免易混淆字符 0/O/1/I）。
const redeemCodeAlphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"

// randomRedeemCode 生成 n 位随机码（crypto/rand，不可预测）。
func randomRedeemCode(n int) (string, error) {
	b := make([]byte, n)
	if _, err := rand.Read(b); err != nil {
		return "", err
	}
	for i := range b {
		b[i] = redeemCodeAlphabet[int(b[i])%len(redeemCodeAlphabet)]
	}
	return string(b), nil
}

// AdminCreateRedeemCodes 批量生成兑换码（2026-11-01 新一轮第 57 轮）。
//
// 运营发活动补偿通常一次需要几十个码，此前只能在前端逐个生成/复制。
// 这里一次生成 count 个随机码（crypto/rand，避免可预测），
// 奖励/次数上限/过期时间与单个创建一致。count 上限 100。
// 极低概率的码冲突（唯一约束 23505）自动重新生成，不中断批次。
func (s *Service) AdminCreateRedeemCodes(ctx context.Context, count int, reward map[string]int, maxUses int, expiresAt *time.Time, audit ...AdminAuditCtx) ([]AdminRedeemCodeView, error) {
	if err := validateRedeemReward(reward); err != nil {
		return nil, err
	}
	if count <= 0 || count > 100 {
		return nil, fmt.Errorf("%w: count 必须在 1..100", ErrBadInput)
	}
	raw, err := json.Marshal(reward)
	if err != nil {
		return nil, err
	}
	out := make([]AdminRedeemCodeView, 0, count)
	var auditCtx *AdminAuditCtx
	if len(audit) > 0 {
		auditCtx = &audit[0]
	}
	// 整批必须**同一事务**落库。改前是逐条 autocommit：第 N 条失败时
	// 接口返回错误，库里却已留下前 N-1 个码 —— 运营拿不到清单，既不知道
	// 哪些码生效，重试又会生成一批新码（旧码仍可兑，奖励重复发放）。
	err = s.DB.Tx(ctx, func(tx txType) error {
		var txErr error
		out, txErr = s.createRedeemCodesTx(ctx, tx, count, raw, reward, maxUses, expiresAt, auditCtx)
		return txErr
	})
	if err != nil {
		return nil, err
	}
	return out, nil
}

// createRedeemCodesTx 是 AdminCreateRedeemCodes 的事务内部分（R86 抽出，
// 幂等键版本在同一事务里复用）。
//
// # 批量建码往返收敛
//
// 改前每码一个 savepoint：tx.Begin（SAVEPOINT）+ QueryRow（INSERT）+
// Commit（RELEASE SAVEPOINT）= 3 次往返/码，100 码最坏 300 次往返。
// 改后一条多行 INSERT ... SELECT FROM unnest(...) RETURNING 一次发完；
// 唯一冲突用 ON CONFLICT (code) DO NOTHING 隔离（PG 不会把事务判为 aborted）。
// redeem_codes 可撞的唯一约束只有 code（id 由序列给），所以这与原先
// savepoint 逐码隔离 23505 的实际语义等价；被跳过的码下一轮补齐，直到凑够 count。
// 正常路径（无冲突）只要 1 次 INSERT 往返 + 可选 1 次审计往返。
//
// 失败语义逐条保持不变：
//   - 唯一冲突（23505）→ 换码重试，不影响其它码；
//   - 其它任何错误（触发器异常 / schema 缺失 / 连接中断 …）→ 整批失败，
//     由调用方事务回滚；审计写失败同理（见函数末尾）。
func (s *Service) createRedeemCodesTx(ctx context.Context, tx pgx.Tx,
	count int, raw []byte, reward map[string]int, maxUses int, expiresAt *time.Time,
	auditCtx *AdminAuditCtx) ([]AdminRedeemCodeView, error) {
	// 幂等键版本绕过 AdminCreateRedeemCodes 的入参校验，直接进这里 ——
	// 白名单必须在这条公共路径上再判一次。
	if err := validateRedeemReward(reward); err != nil {
		return nil, err
	}
	out := make([]AdminRedeemCodeView, 0, count)
	seen := map[string]bool{}
	for len(out) < count {
		need := count - len(out)
		codes := make([]string, 0, need)
		for len(codes) < need {
			code, err := randomRedeemCode(12)
			if err != nil {
				return nil, fmt.Errorf("generate redeem code: %w", err)
			}
			if seen[code] {
				continue
			}
			seen[code] = true
			codes = append(codes, code)
		}
		// 一条多行 INSERT 发完 need 个码；ON CONFLICT (code) DO NOTHING
		// 把 code 唯一冲突吞成「跳过该行」，不再让整个事务进入 aborted 状态。
		rows, err := tx.Query(ctx, `
			INSERT INTO redeem_codes (code, reward, max_uses, expires_at)
			SELECT c.code, $2::jsonb, $3, $4
			FROM unnest($1::text[]) AS c(code)
			ON CONFLICT (code) DO NOTHING
			RETURNING id, code, expires_at`, codes, raw, maxUses, expiresAt)
		if err != nil {
			return nil, fmt.Errorf("create redeem code: %w", err)
		}
		for rows.Next() {
			var id int
			var code string
			var storedExpiresAt *time.Time
			if err := rows.Scan(&id, &code, &storedExpiresAt); err != nil {
				rows.Close()
				return nil, fmt.Errorf("create redeem code: %w", err)
			}
			out = append(out, AdminRedeemCodeView{
				ID: id, Code: code, Reward: reward, MaxUses: maxUses,
				ExpiresAt: storedExpiresAt, Enabled: true,
			})
		}
		if err := rows.Err(); err != nil {
			rows.Close()
			return nil, fmt.Errorf("create redeem code: %w", err)
		}
		rows.Close()
		// 本轮若有码被 ON CONFLICT 跳过，out 不足 count，下一轮换码补齐。
	}
	// R34：整批码与「谁生成了这一批」的审计在同一事务里提交。
	// 审计写不进去就一个码都不留 —— 宁可让运营重试，也不留一批
	// 没有任何来源证据的可兑换码（尤其本接口一次最多 100 个）。
	if auditCtx != nil {
		// 只为审计记数量；逐个码不写进 detail（100 个码会让审计行膨胀，
		// 清单本来就在 redeem_codes 里，可以按生成时间反查）。
		if err := s.AuditTx(ctx, tx, *auditCtx, "create_redeem_code", "batch", map[string]any{
			"count": count, "reward": reward, "max_uses": maxUses, "expires_at": expiresAt,
		}); err != nil {
			return nil, err
		}
	}
	return out, nil
}

// AdminCreateRedeemCodesIdem 是批量生成兑换码的幂等键版本（R86）。
// 响应形状与 handler 现状一致：{"items": [...]}。
func (s *Service) AdminCreateRedeemCodesIdem(ctx context.Context,
	count int, reward map[string]int, maxUses int, expiresAt *time.Time,
	key, reqHash string, audit AdminAuditCtx) (body []byte, replayed bool, err error) {
	if count <= 0 || count > 100 {
		return nil, false, fmt.Errorf("%w: count 必须在 1..100", ErrBadInput)
	}
	raw, err := json.Marshal(reward)
	if err != nil {
		return nil, false, err
	}
	// 键空间按管理员隔离（理由见 AdminGrantCurrencyIdem）。
	return s.RunIdempotent(ctx, fmt.Sprintf("admin.redeem-codes.batch:%d", audit.AdminID), key, reqHash,
		func(tx pgx.Tx) (any, error) {
			items, err := s.createRedeemCodesTx(ctx, tx, count, raw, reward, maxUses, expiresAt, &audit)
			if err != nil {
				return nil, err
			}
			return map[string]any{"items": items}, nil
		})
}

// AdminExportRedeemCodes 导出兑换码列表为 CSV（2026-10-31 实质优化第 37 轮；
// 2026-11-03 R30 起支持与列表同口径的 keyword / enabled / expired 筛选）。
//
// 与用户/战报/审计导出同族：运营需要把已生成码的清单带走做线下核对/
// 客服分发。UTF-8 BOM（Excel 中文兼容），上限 100_000 行。
func (s *Service) AdminExportRedeemCodes(ctx context.Context, keyword string, enabled, expired *bool) ([]byte, error) {
	kw, err := trimAdminKeyword(keyword)
	if err != nil {
		return nil, err
	}
	escaped := strings.NewReplacer(`\`, `\\`, `%`, `\%`, `_`, `\_`).Replace(kw)
	pattern := "%" + escaped + "%"
	where := `($1 = '' OR code ILIKE $2) AND ($3::boolean IS NULL OR enabled = $3)`
	if expired != nil {
		if *expired {
			where += ` AND expires_at IS NOT NULL AND expires_at < now()`
		} else {
			where += ` AND (expires_at IS NULL OR expires_at >= now())`
		}
	}
	rows, err := s.pool.Query(ctx,
		`SELECT id, code, reward, max_uses, used_count, expires_at, enabled
		 FROM redeem_codes WHERE `+where+` ORDER BY id LIMIT 100001`,
		kw, pattern, enabled)
	if err != nil {
		return nil, fmt.Errorf("export redeem codes: %w", err)
	}
	defer rows.Close()

	buf := s.newExportBuffer()
	buf.WriteString("\xEF\xBB\xBF")
	w := csv.NewWriter(buf)
	header := []string{"id", "code", "reward", "max_uses", "used_count", "expires_at", "enabled"}
	if err := w.Write(header); err != nil {
		return nil, fmt.Errorf("write csv header: %w", err)
	}

	n := 0
	for rows.Next() {
		n++
		var id, maxUses, usedCount int
		var code string
		var rewardRaw []byte
		var expiresAt *time.Time
		var enabled bool
		if err := rows.Scan(&id, &code, &rewardRaw, &maxUses, &usedCount, &expiresAt, &enabled); err != nil {
			return nil, fmt.Errorf("scan redeem code: %w", err)
		}
		var m map[string]int
		// R32：与列表 `AdminListRedeemCodes` 对齐的 fail-loud。
		// 此前这里是 `if err := json.Unmarshal(...); err == nil { ... }`：
		// 坏 reward 被静默渲染成空列，导出看起来像「这个码什么都不给」。
		// 导出是运营线下核对/客服分发的依据，静默空列会被当成事实。
		if err := json.Unmarshal(rewardRaw, &m); err != nil {
			return nil, fmt.Errorf("export redeem codes: code %s has invalid reward jsonb: %w", code, err)
		}
		parts := make([]string, 0, len(m))
		for k, v := range m {
			parts = append(parts, k+":"+strconv.Itoa(v))
		}
		sort.Strings(parts)
		rewardText := strings.Join(parts, " ")
		rec := []string{
			strconv.Itoa(id),
			code,
			rewardText,
			strconv.Itoa(maxUses),
			strconv.Itoa(usedCount),
			formatNullableTime(expiresAt),
			strconv.FormatBool(enabled),
		}
		if err := writeCSVRow(w, rec); err != nil {
			return nil, fmt.Errorf("write csv row: %w", err)
		}
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if n > adminExportMaxRows {
		return nil, exportTooLarge(n)
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return nil, fmt.Errorf("flush csv: %w", err)
	}
	return buf.Bytes(), nil
}

// formatNullableTime 把可空时间转成 CSV 单元格（NULL → 空串）。
func formatNullableTime(t *time.Time) string {
	if t == nil {
		return ""
	}
	return t.Format(time.RFC3339)
}

// AdminSetRedeemCodeEnabled 启用/禁用兑换码（2026-10-31 实质优化第 24 轮）。
//
// 此前兑换码只有创建/列表，运营创建错误码后**无法停用**（只能等过期）。
// 禁用后 `Redeem` 的 SQL 已带 `AND enabled`，玩家端立即无法兑换；
// `expires_at` 保留不动 —— 重新启用后仍按原过期时间失效。
func (s *Service) AdminSetRedeemCodeEnabled(ctx context.Context, id int, enabled bool, audit ...AdminAuditCtx) (AdminRedeemCodeView, error) {
	var v AdminRedeemCodeView
	var rewardRaw []byte
	var expiresAt *time.Time
	// R40：启停与审计同一事务。停用是止损动作（码泄露/发错奖励），
	// 「停了但没人知道谁停的」同样是无法追溯的事故。
	err := s.DB.Tx(ctx, func(tx txType) error {
		// R74：审计要自包含 —— 先读改前值（同事务），detail 里记
		// 码文本 + before/after。只记新值时，「停用前它是什么状态」
		// 与「这是哪张码」都得靠人肉 join，且对象被删后就永远答不上。
		var beforeEnabled bool
		if err := tx.QueryRow(ctx,
			`SELECT enabled FROM redeem_codes WHERE id = $1`, id).Scan(&beforeEnabled); err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 兑换码 %d 不存在", ErrNotFound, id)
			}
			return fmt.Errorf("read redeem code before toggle: %w", err)
		}
		row := tx.QueryRow(ctx,
			`UPDATE redeem_codes SET enabled = $2
			 WHERE id = $1
			 RETURNING id, code, reward, max_uses, used_count, expires_at, enabled`,
			id, enabled)
		if err := row.Scan(&v.ID, &v.Code, &rewardRaw, &v.MaxUses, &v.UsedCount, &expiresAt, &v.Enabled); err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 兑换码 %d 不存在", ErrNotFound, id)
			}
			return fmt.Errorf("set redeem code enabled: %w", err)
		}
		if len(audit) > 0 {
			if err := s.AuditTx(ctx, tx, audit[0], "set_redeem_enabled", strconv.Itoa(id),
				map[string]any{
					"code":   v.Code,
					"before": map[string]any{"enabled": beforeEnabled},
					"after":  map[string]any{"enabled": enabled},
				}); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return AdminRedeemCodeView{}, err
	}
	if err := json.Unmarshal(rewardRaw, &v.Reward); err != nil {
		return AdminRedeemCodeView{}, fmt.Errorf("unmarshal redeem reward: %w", err)
	}
	v.ExpiresAt = expiresAt
	return v, nil
}

// AdminUpdateRedeemCode 更新兑换码（2026-10-31 实质优化第 25 轮）。
//
// 第 24 轮补上了启用/禁用，但运营想改奖励/次数上限/过期时间仍只能
// 停用后重建（码本身会变，已印刷/已分享的码全部作废）。这里补上编辑。
func (s *Service) AdminUpdateRedeemCode(ctx context.Context, id int, reward map[string]int, maxUses int, expiresAt *time.Time, audit ...AdminAuditCtx) (AdminRedeemCodeView, error) {
	if len(reward) == 0 {
		return AdminRedeemCodeView{}, fmt.Errorf("%w: 奖励不能为空", ErrBadInput)
	}
	// R132：编辑路径与创建路径同一白名单 —— 否则「建码时校验」可以被
	// 「改奖励」绕过，运营仍能把码改成没人能兑的 diamond。
	if err := validateRedeemReward(reward); err != nil {
		return AdminRedeemCodeView{}, err
	}
	if maxUses <= 0 {
		maxUses = 1
	}
	raw, err := json.Marshal(reward)
	if err != nil {
		return AdminRedeemCodeView{}, err
	}
	var v AdminRedeemCodeView
	var rewardRaw []byte
	var vExpiresAt *time.Time
	// R40：编辑与审计同一事务。改奖励/次数上限会直接改变已发码的价值，
	// 「内容改了但没有操作记录」是比「没改」更糟的状态。
	//
	// `used_count <= $3` 是**行为级**护栏：把上限调到已使用次数以下会撞
	// `chk_redeem_uses`（23514）—— 那是 CHECK 约束的内部细节，经 %w 冒到
	// HTTP 层只会变成 500「update redeem code: ERROR: new row violates ...」。
	// 放在 UPDATE 谓词里还能防并发：同时有玩家在兑换时，谓词会重判 used_count。
	err = s.DB.Tx(ctx, func(tx txType) error {
		// R74：先读改前快照（同事务）供审计。UPDATE 的零行歧义
		// （不存在 vs 上限低于已用）沿用下方既有区分，不改语义。
		var beforeCode string
		var beforeRewardRaw []byte
		var beforeMaxUses int
		var beforeExpiresAt *time.Time
		if rerr := tx.QueryRow(ctx,
			`SELECT code, reward, max_uses, expires_at FROM redeem_codes WHERE id = $1`, id).
			Scan(&beforeCode, &beforeRewardRaw, &beforeMaxUses, &beforeExpiresAt); rerr != nil {
			if errors.Is(rerr, pgx.ErrNoRows) {
				return fmt.Errorf("%w: 兑换码 %d 不存在", ErrNotFound, id)
			}
			return fmt.Errorf("read redeem code before update: %w", rerr)
		}
		var beforeReward map[string]int
		if uerr := json.Unmarshal(beforeRewardRaw, &beforeReward); uerr != nil {
			return fmt.Errorf("unmarshal before reward: %w", uerr)
		}
		row := tx.QueryRow(ctx,
			`UPDATE redeem_codes SET reward = $2, max_uses = $3, expires_at = $4
			 WHERE id = $1 AND used_count <= $3
			 RETURNING id, code, reward, max_uses, used_count, expires_at, enabled`,
			id, raw, maxUses, expiresAt)
		if err := row.Scan(&v.ID, &v.Code, &rewardRaw, &v.MaxUses, &v.UsedCount, &vExpiresAt, &v.Enabled); err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				// 零行有两种原因：码不存在，或新上限小于已用次数。先查存在性
				// 再给可操作的原因，而不是把 CHECK 约束名丢给调用方。
				var used int
				qerr := tx.QueryRow(ctx,
					`SELECT used_count FROM redeem_codes WHERE id = $1`, id).Scan(&used)
				if errors.Is(qerr, pgx.ErrNoRows) {
					return fmt.Errorf("%w: 兑换码 %d 不存在", ErrNotFound, id)
				}
				if qerr != nil {
					return fmt.Errorf("check redeem code usage: %w", qerr)
				}
				return fmt.Errorf(
					"%w: 新上限 %d 小于已使用次数 %d（已发出的兑换记录无法收回）",
					ErrBadInput, maxUses, used)
			}
			return fmt.Errorf("update redeem code: %w", err)
		}
		if len(audit) > 0 {
			if err := s.AuditTx(ctx, tx, audit[0], "update_redeem_code", strconv.Itoa(id),
				map[string]any{
					"code": beforeCode,
					"before": map[string]any{
						"reward":     beforeReward,
						"max_uses":   beforeMaxUses,
						"expires_at": beforeExpiresAt,
					},
					"after": map[string]any{
						"reward":     reward,
						"max_uses":   maxUses,
						"expires_at": expiresAt,
					},
				}); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return AdminRedeemCodeView{}, err
	}
	if err := json.Unmarshal(rewardRaw, &v.Reward); err != nil {
		return AdminRedeemCodeView{}, fmt.Errorf("unmarshal redeem reward: %w", err)
	}
	v.ExpiresAt = vExpiresAt
	return v, nil
}

// AdminExportAnnouncements 导出公告列表为 CSV（2026-10-31 实质优化第 38 轮；
// 2026-11-03 R30 起支持与列表同口径的 published / 创建日期筛选）。
//
// 与兑换码/用户/战报/审计导出同族：运营需要把公告清单带走做归档。
// UTF-8 BOM，上限 100_000 行。
func (s *Service) AdminExportAnnouncements(ctx context.Context, published *bool, dateFrom, dateTo *time.Time) ([]byte, error) {
	where := `($1::boolean IS NULL OR published = $1)
	          AND ($2::timestamptz IS NULL OR created_at >= $2)
	          AND ($3::timestamptz IS NULL OR created_at < $3)`
	rows, err := s.pool.Query(ctx,
		`SELECT id, title, body, published, published_at, created_at
		 FROM announcements WHERE `+where+` ORDER BY id LIMIT 100001`,
		published, dateFrom, dateTo)
	if err != nil {
		return nil, fmt.Errorf("export announcements: %w", err)
	}
	defer rows.Close()

	buf := s.newExportBuffer()
	buf.WriteString("\xEF\xBB\xBF")
	w := csv.NewWriter(buf)
	header := []string{"id", "title", "body", "published", "published_at", "created_at"}
	if err := w.Write(header); err != nil {
		return nil, fmt.Errorf("write csv header: %w", err)
	}

	n := 0
	for rows.Next() {
		n++
		var id int
		var title, body string
		var published bool
		var publishedAt, createdAt *time.Time
		if err := rows.Scan(&id, &title, &body, &published, &publishedAt, &createdAt); err != nil {
			return nil, fmt.Errorf("scan announcement: %w", err)
		}
		rec := []string{
			strconv.Itoa(id),
			title,
			body,
			strconv.FormatBool(published),
			formatNullableTime(publishedAt),
			formatNullableTime(createdAt),
		}
		if err := writeCSVRow(w, rec); err != nil {
			return nil, fmt.Errorf("write csv row: %w", err)
		}
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if n > adminExportMaxRows {
		return nil, exportTooLarge(n)
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return nil, fmt.Errorf("flush csv: %w", err)
	}
	return buf.Bytes(), nil
}

// AdminListAuditLogs 返回操作审计。
//
// action / adminID / dateFrom / dateTo 均为可选筛选（2026-10-31 新一轮
// 第 18 轮）：空 action 不过滤、adminID=0 不过滤、nil 日期不过滤。
// R74：新增 target 过滤 —— 「这个兑换码/这个玩家被动过几次、谁动的」
// 必须能一次查出，全表翻页在实际运营里等于查不了。
// t23：target 改为子串（strpos 字面量），并新增 username 过滤与 ip 列。
// t27：新增 ip 过滤（**精确匹配**，见下方注释）。
func (s *Service) AdminListAuditLogs(ctx context.Context, limit, offset int, action string, adminID int64, dateFrom, dateTo *time.Time, target, username, ip string) ([]AdminAuditLogView, int64, error) {
	limit = clampLimit(limit, 100, 500)
	// ⚠️ 2026-10-21（二轮审计 P2）：负 offset / 负 limit 必须夹住 ——
	// 否则 PostgreSQL 直接报 `OFFSET must not be negative` → 整页 500。
	if offset < 0 {
		offset = 0
	}
	// ⚠️ 2026-10-21（二轮审计 P2-6）：`total` 必须是**全量行数**，
	// 不是当前页的条数 —— 前端要拿它算页数。
	action = strings.TrimSpace(action)
	target = strings.TrimSpace(target)
	username = strings.TrimSpace(username)
	ip = strings.TrimSpace(ip)
	// 操作类型 / 管理员 / 日期范围筛选（2026-10-31 新一轮第 18 轮）。
	// `$1 = ''` 与 `$2 = 0` 是「不过滤」哨兵；`$3/$4` 是日期（nil → NULL）。
	// `$5` 是 target 子串（'' → 不过滤；strpos 避免用户输入 %/_ 被当通配符）。
	// `$6` 是管理员用户名（'' → 不过滤）。
	// `$7` 是 IP（'' → 不过滤）。
	//
	// # 为什么 IP 用精确匹配而不是子串/前缀（t27）
	//
	// IP 是一个**地址**，不是一个可检索的文本：前缀匹配 `192.0.2.1`
	// 会同时命中 `192.0.2.10`/`192.0.2.12`，运营会把别人的操作算到这个地址头上
	// （审计里「归错人」比「查不到」严重得多）。要查网段就导出 CSV 后再筛，
	// 或者输入完整地址逐条看。空串 = 不过滤（与其它过滤参数同一哨兵）。
	//
	// 列表查询的 limit/offset 占 $8/$9，COUNT 查询没有它们。
	// $2 > 0 时 `admin_id = $2` 与旧 `COALESCE(admin_id, 0) = $2` 等价
	// （NULL 行两种写法都排除），但 COALESCE 包住列会让
	// (admin_id, id DESC) 索引（00037）失效。
	where := `($1 = '' OR action = $1)
	          AND ($2::bigint = 0 OR admin_id = $2)
	          AND ($3::timestamptz IS NULL OR created_at >= $3)
	          AND ($4::timestamptz IS NULL OR created_at < $4)
	          AND ($5 = '' OR strpos(target, $5) > 0)
	          AND ($6 = '' OR username = $6)
	          AND ($7 = '' OR ip = $7)`
	countArgs := []any{action, adminID, dateFrom, dateTo, target, username, ip}
	listArgs := []any{action, adminID, dateFrom, dateTo, target, username, ip, limit, offset}

	var total int64
	if err := s.pool.QueryRow(ctx, `SELECT COUNT(*) FROM admin_audit_logs WHERE `+where, countArgs...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("admin admin_audit_logs count: %w", err)
	}
	// ⚠️ fail-loud 的取舍（2026-10-21 二轮审计 P2 复核后确认是**有意设计**）：
	// 坏 jsonb 会让**整页** 500 —— 一行坏数据挡住了另外 49 行好数据。
	//
	// 但这是**故意的**：第 149 轮的 fail-loud 清扫要求这些方法对坏
	// jsonb **报错**（`failloud_sweep_test.go` 在守），反面是「静默显示成空」——
	// 那正是本仓库反复要消灭的那类缺陷。
	//
	// 而 500 只回一句通用文案也是**有意的安全姿态**（不泄漏 DB 报错 / SQL 片段），
	// 具体是哪一行坏，进服务端日志（见 httpapi/middleware.go 的 failErr）。
	//
	// 写在这里是为了让下一次审计**不要**再把它当新问题报一遍。
	// 要改它 = 改一个有测试守卫的**刻意决定**，那是产品决策，不是修 bug。
	rows, err := s.pool.Query(ctx,
		`SELECT id, admin_id, username, action, target, ip, detail, created_at
		 FROM admin_audit_logs WHERE `+where+` ORDER BY id DESC LIMIT $8 OFFSET $9`, listArgs...)
	if err != nil {
		return nil, 0, err
	}
	defer rows.Close()
	var out []AdminAuditLogView
	for rows.Next() {
		var id, adminID *int64
		var username, action, target, ip string
		var detail []byte
		var createdAt time.Time
		if err := rows.Scan(&id, &adminID, &username, &action, &target, &ip, &detail, &createdAt); err != nil {
			return nil, 0, err
		}
		var d any
		// 2026-10-21: this used to be `_ = json.Unmarshal(detail, &d)`, so a
		// broken payload became null -- indistinguishable from "no detail at
		// all". The write side already writes {"detail_error": ...}; the read
		// side must not pretend a broken payload is an empty one.
		if err := json.Unmarshal(detail, &d); err != nil {
			return nil, 0, fmt.Errorf("admin audit logs: entry %v has invalid detail jsonb: %w", id, err)
		}
		out = append(out, AdminAuditLogView{
			ID: id, AdminID: adminID, Username: username, Action: action,
			Target: target, IP: ip, Detail: d, CreatedAt: createdAt,
		})
	}
	return out, total, rows.Err()
}

// AdminExportAuditLogs 导出审计日志为 CSV（2026-10-30 实质优化第 15 轮）。
//
// 与用户/战报导出同族：合规归档需要全量快照而不是分页。
// 上限 100_000 行；UTF-8 BOM（Excel 中文兼容）。
//
// 与列表的差异：detail 是原始 JSONB 文本**不解析**直接导出 ——
// 列表对坏 jsonb 报 500 是 fail-loud 的有意取舍（见 AdminListAuditLogs），
// 而导出是归档，应尽量把原始证据留下来，不能被一行坏数据中断。
func (s *Service) AdminExportAuditLogs(ctx context.Context, action string, adminID int64, dateFrom, dateTo *time.Time, target, username, ip string) ([]byte, error) {
	action = strings.TrimSpace(action)
	target = strings.TrimSpace(target)
	username = strings.TrimSpace(username)
	ip = strings.TrimSpace(ip)
	// 与列表同口径的筛选（2026-10-31 新一轮第 18 轮；R74 补 target；t23 补 username 与 target 子串；
	// t27 补 ip 精确匹配）。
	where := `($1 = '' OR action = $1)
	          AND ($2::bigint = 0 OR admin_id = $2)
	          AND ($3::timestamptz IS NULL OR created_at >= $3)
	          AND ($4::timestamptz IS NULL OR created_at < $4)
	          AND ($5 = '' OR strpos(target, $5) > 0)
	          AND ($6 = '' OR username = $6)
	          AND ($7 = '' OR ip = $7)`
	rows, err := s.pool.Query(ctx,
		`SELECT id, admin_id, username, action, target, ip, detail, created_at
		 FROM admin_audit_logs WHERE `+where+` ORDER BY id DESC LIMIT 100001`,
		action, adminID, dateFrom, dateTo, target, username, ip)
	if err != nil {
		return nil, fmt.Errorf("export audit logs: %w", err)
	}
	defer rows.Close()

	buf := s.newExportBuffer()
	buf.WriteString("\xEF\xBB\xBF")
	w := csv.NewWriter(buf)
	header := []string{"id", "admin_id", "username", "action", "target", "ip", "detail", "created_at"}
	if err := w.Write(header); err != nil {
		return nil, fmt.Errorf("write csv header: %w", err)
	}

	n := 0
	for rows.Next() {
		n++
		var id, adminID *int64
		var username, action, target, ip string
		var detail []byte
		var createdAt time.Time
		if err := rows.Scan(&id, &adminID, &username, &action, &target, &ip, &detail, &createdAt); err != nil {
			return nil, fmt.Errorf("scan export audit log: %w", err)
		}
		rec := []string{
			nullableID(id),
			nullableID(adminID),
			username,
			action,
			target,
			ip,
			string(detail),
			createdAt.Format(time.RFC3339),
		}
		if err := writeCSVRow(w, rec); err != nil {
			return nil, fmt.Errorf("write csv row: %w", err)
		}
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if n > adminExportMaxRows {
		return nil, exportTooLarge(n)
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return nil, fmt.Errorf("flush csv: %w", err)
	}
	return buf.Bytes(), nil
}

// nullableID 把可空 id 转成 CSV 单元格（NULL → 空串）。
func nullableID(id *int64) string {
	if id == nil {
		return ""
	}
	return strconv.FormatInt(*id, 10)
}
