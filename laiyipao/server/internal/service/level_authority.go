// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"sort"
	"sync"
	"time"

	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/store"
)

// D1（2026-12-15 产品拍板 (a) 表权威）：玩家的关卡内容来自 levels / level_waves 表，
// 不再来自纯生成器。生成器只负责首次播种与「重新生成」；一旦运营改表，玩家侧必须读到。
//
// 假设（PRD Outstanding Questions，无新指令时取最小实现）：
//   - 读库策略 = 进程内缓存 + 写后失效（不是每请求查库），因为 /config 是最热端点；
//   - 失效 = 后台关卡写 / 重新生成成功后显式 InvalidatePlayerLevels，
//     并加 30 秒 TTL 兜底多实例部署下的写后短暂不一致；
//   - error 语义 = LoadGameConfig 保持不返回 error：缓存有效就用缓存（含陈旧缓存），
//     冷启动且读库失败才退回生成器；失败原因记在最近一次错误里供管理端观测，
//     绝不把错误转成 500 或空配置。
//   - 元素上限 / 护甲 / 最大反应层 / 理论满分等派生字段仍由生成器按关号计算，
//     因为表里没有这些列，且它们不随运营调参变化。

const playerAuthorityTable = "table"
const tableAuthorityAppliedToPlayers = true

type generatedLevelRow struct {
	domain.GeneratedLevel
	// Enabled 是 levels.enabled：运营在后台「停用」一关时置 false。
	// 它不是展示字段 —— 选关列表与开战入口都要据此关闭（见 levelLookup）。
	Enabled   bool
	UpdatedAt time.Time
}

type waveRow struct {
	WaveIndex int
	Spawns    []byte
}

type levelTableSource interface {
	load(ctx context.Context) ([]generatedLevelRow, error)
	loadWaves(ctx context.Context) (map[int][]waveRow, error)
	invalidate()
}

type dbLevelTableSource struct {
	pool *store.Pool
}

func (s *dbLevelTableSource) load(ctx context.Context) ([]generatedLevelRow, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id, chapter, name, seed, base_hp, wave_count, difficulty, energy_cost,
		       star_targets, terrain_config, is_boss, enabled, updated_at
		  FROM levels ORDER BY id`)
	if err != nil {
		return nil, fmt.Errorf("load levels: %w", err)
	}
	defer rows.Close()
	var out []generatedLevelRow
	for rows.Next() {
		var (
			gl      domain.GeneratedLevel
			starRaw []byte
			terrain []byte
			enabled bool
			updated time.Time
		)
		if err := rows.Scan(&gl.ID, &gl.Chapter, &gl.Name, &gl.Seed, &gl.BaseHP,
			&gl.WaveCount, &gl.Difficulty, &gl.EnergyCost, &starRaw, &terrain,
			&gl.IsBoss, &enabled, &updated); err != nil {
			return nil, fmt.Errorf("scan level: %w", err)
		}
		if err := json.Unmarshal(starRaw, &gl.StarTargets); err != nil {
			return nil, fmt.Errorf("level %d star_targets: %w", gl.ID, err)
		}
		if err := json.Unmarshal(terrain, &gl.Terrain); err != nil {
			return nil, fmt.Errorf("level %d terrain_config: %w", gl.ID, err)
		}
		out = append(out, generatedLevelRow{GeneratedLevel: gl, Enabled: enabled, UpdatedAt: updated})
	}
	return out, rows.Err()
}

func (s *dbLevelTableSource) loadWaves(ctx context.Context) (map[int][]waveRow, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT level_id, wave_index, spawns FROM level_waves ORDER BY level_id, wave_index`)
	if err != nil {
		return nil, fmt.Errorf("load level waves: %w", err)
	}
	defer rows.Close()
	out := make(map[int][]waveRow)
	for rows.Next() {
		var id int
		var wr waveRow
		if err := rows.Scan(&id, &wr.WaveIndex, &wr.Spawns); err != nil {
			return nil, fmt.Errorf("scan level wave: %w", err)
		}
		out[id] = append(out[id], wr)
	}
	return out, rows.Err()
}

func (*dbLevelTableSource) invalidate() {}

type playerLevelSnapshot struct {
	levels []domain.GeneratedLevel
	waves  map[int][]domain.Wave
	// disabled 是「运营已停用」的关卡集合（levels.enabled = false）。
	//
	// 用「停用集合」而不是「启用集合」：缺数据时必须按**可用**处理。
	// 启用集合的零值 false 会把任何没有显式填 enabled 的数据源整片隐藏
	// （实测：表权威的固定夹具摘要直接变空），而 enabled 列的默认值本来就是 true。
	disabled map[int]bool
	// gen 是这份快照的代次：快照被替换或被失效时都会变。
	// /config 的内容版本按它记忆化，避免每请求重算 167KB 配置的哈希。
	gen uint64
}

type levelAuthorityCache struct {
	mu       sync.RWMutex
	source   levelTableSource
	ttl      time.Duration
	loadedAt time.Time
	snapshot playerLevelSnapshot
	lastErr  error
	// loading 非 nil 表示已有一个请求在锁外加载；其它请求等它结束，
	// 而不是各自再查一遍库（singleflight）。
	loading chan struct{}
	// gen 在 invalidate 时递增：加载途中被失效的快照不得再写回缓存。
	gen uint64
}

func newLevelAuthorityCache(source levelTableSource) *levelAuthorityCache {
	return &levelAuthorityCache{source: source, ttl: 30 * time.Second}
}

func (c *levelAuthorityCache) invalidate() {
	c.mu.Lock()
	c.gen++
	c.loadedAt = time.Time{}
	c.mu.Unlock()
	c.source.invalidate()
}

// freshLocked 报告缓存是否仍然有效；调用方必须持锁。
func (c *levelAuthorityCache) freshLocked() bool {
	return !c.loadedAt.IsZero() && time.Since(c.loadedAt) < c.ttl
}

func (c *levelAuthorityCache) get(ctx context.Context) (playerLevelSnapshot, error) {
	if c.source == nil {
		return playerLevelSnapshot{}, fmt.Errorf("关卡表数据源未初始化")
	}
	for {
		c.mu.RLock()
		if c.freshLocked() {
			snap := c.snapshot
			c.mu.RUnlock()
			return snap, nil
		}
		c.mu.RUnlock()

		c.mu.Lock()
		if c.freshLocked() {
			snap := c.snapshot
			c.mu.Unlock()
			return snap, nil
		}
		if wait := c.loading; wait != nil {
			// 已有请求在加载：等它结束，成功就复用、失败就一并报错，
			// 避免库持续失败时等待者轮流反复查库。
			c.mu.Unlock()
			select {
			case <-wait:
				c.mu.RLock()
				fresh := c.freshLocked()
				snap, err := c.snapshot, c.lastErr
				c.mu.RUnlock()
				if err != nil || fresh {
					return snap, err
				}
				// 加载途中被 invalidate：结果没有写回缓存，重新来一次。
				continue
			case <-ctx.Done():
				c.mu.RLock()
				snap := c.snapshot
				c.mu.RUnlock()
				return snap, ctx.Err()
			}
		}
		wait := make(chan struct{})
		c.loading = wait
		gen := c.gen
		c.mu.Unlock()

		// 关键：加载（DB I/O + 每关一次生成）在锁外进行，读方不再被它挡住。
		//
		// 收尾必须走 defer：加载 panic 时若跳过 c.loading = nil / close(wait)，
		// 之后每个读都会卡在 <-wait 上直到各自 ctx 超时（HTTP 层 recover 后
		// 进程还活着，但关卡权威已死到重启）。与 ttlcache.getOrLoad 同一形状。
		var snap playerLevelSnapshot
		var err error
		var prev playerLevelSnapshot
		loaded := false
		func() {
			defer func() {
				c.mu.Lock()
				if loaded && err == nil && c.gen == gen {
					c.gen++
					snap.gen = c.gen
					c.snapshot, c.loadedAt, c.lastErr = snap, time.Now(), nil
				} else {
					// 没写回缓存：带上旧代次，记忆化方不会把它当新快照复用。
					snap.gen = gen
					if err != nil {
						c.lastErr = err
					} else if !loaded {
						// panic 展开：等待者要拿到明确错误，而不是零值快照当成功。
						c.lastErr = errCacheLoadPanicked
					}
				}
				c.loading = nil
				close(wait)
				prev = c.snapshot
				c.mu.Unlock()
			}()
			snap, err = c.load(ctx)
			loaded = true
		}()
		if err != nil {
			return prev, err
		}
		// 加载途中被 invalidate 时不写回缓存（下次读会重查），但本次结果仍可用。
		return snap, nil
	}
}

func (c *levelAuthorityCache) load(ctx context.Context) (playerLevelSnapshot, error) {
	rows, err := c.source.load(ctx)
	if err != nil {
		return playerLevelSnapshot{}, err
	}
	snap := playerLevelSnapshot{
		levels:   make([]domain.GeneratedLevel, 0, len(rows)),
		waves:    make(map[int][]domain.Wave),
		disabled: make(map[int]bool),
	}
	for _, row := range rows {
		gl := row.GeneratedLevel
		if !row.Enabled {
			snap.disabled[gl.ID] = true
		}
		// 派生字段不进表：沿用生成器的确定性值（每关一次纯函数）。
		g := domain.GenerateLevel(gl.ID)
		gl.ElementCap, gl.ArmorPermille, gl.MaxReactionTier, gl.MaxScore =
			g.ElementCap, g.ArmorPermille, g.MaxReactionTier, g.MaxScore
		if gl.Seed == 0 {
			gl.Seed = g.Seed
		}
		snap.levels = append(snap.levels, gl)
	}
	// 一次查完全部波次：逐关查库在 100 关时是 100 次多余往返。
	allWaves, err := c.source.loadWaves(ctx)
	if err != nil {
		return playerLevelSnapshot{}, err
	}
	for i := range snap.levels {
		lv := &snap.levels[i]
		wrows := allWaves[lv.ID]
		ws := make([]domain.Wave, 0, len(wrows))
		for _, wr := range wrows {
			var spawns []domain.Spawn
			if err := json.Unmarshal(wr.Spawns, &spawns); err != nil {
				return playerLevelSnapshot{}, fmt.Errorf("level %d wave %d spawns: %w", lv.ID, wr.WaveIndex, err)
			}
			ws = append(ws, domain.Wave{Index: wr.WaveIndex, Spawns: spawns})
		}
		sort.Slice(ws, func(i, j int) bool { return ws[i].Index < ws[j].Index })
		snap.waves[lv.ID] = ws
		// levels.wave_count 只是表头：真正刷多少怪由 level_waves 决定。
		//
		// 两个后台写入口写同一事实：波次抽屉在事务里同步 wave_count =
		// len(waves)，而关卡编辑弹窗（AdminUpdateLevel）可以单独改这个数字。
		// 两者不一致时以真实波次为准：结算的 wave_reached / card_picks 上界
		// （domain.ValidateSettle）与客户端 HUD 的「N/M」都读这个字段，
		// 表头偏小会把打满全波的合法战报判成 wave_exceeded。
		if len(ws) > 0 {
			lv.WaveCount = len(ws)
		}
	}
	return snap, nil
}

func (c *levelAuthorityCache) summaryLevels(ctx context.Context) ([]domain.LevelSummary, error) {
	out, _, err := c.summaryLevelsWithGen(ctx)
	return out, err
}

// summaryLevelsWithGen 与 summaryLevels 相同，另返回快照代次：
// 代次不变 ⇒ 关卡内容不变，调用方可据此记忆化派生结果。
func (c *levelAuthorityCache) summaryLevelsWithGen(ctx context.Context) ([]domain.LevelSummary, uint64, error) {
	snap, err := c.get(ctx)
	if err != nil {
		return nil, snap.gen, err
	}
	if len(snap.levels) == 0 {
		return nil, snap.gen, fmt.Errorf("关卡表为空")
	}
	out := make([]domain.LevelSummary, 0, len(snap.levels))
	for _, gl := range snap.levels {
		// 停用的关卡不进选关列表（与开战入口同一个判据，见 levelLookup）。
		if snap.disabled[gl.ID] {
			continue
		}
		out = append(out, domain.Summarize(gl))
	}
	return out, snap.gen, nil
}

func (c *levelAuthorityCache) level(ctx context.Context, id int) (domain.GeneratedLevel, error) {
	return c.levelLookup(ctx, id, false)
}

// levelPlayable 是「玩家要进入这一关」的入口（/levels/:id 与开战）：
// 与 level 相同，但表里 enabled=false 的关卡一律 ErrNotFound。
//
// 与 level 分开而不是直接改 level：结算/放弃读的是**已经开出去的局**，
// 运营在局中途停用关卡不该让在途玩家既拿不到结果也退不了体力。
func (c *levelAuthorityCache) levelPlayable(ctx context.Context, id int) (domain.GeneratedLevel, error) {
	return c.levelLookup(ctx, id, true)
}

// levelLookup 是 level / levelPlayable 的共用实现；forPlay 为真时额外要求
// 关卡未被停用。
func (c *levelAuthorityCache) levelLookup(ctx context.Context, id int, forPlay bool) (domain.GeneratedLevel, error) {
	snap, err := c.get(ctx)
	if err != nil {
		return domain.GeneratedLevel{}, err
	}
	for _, gl := range snap.levels {
		if gl.ID == id {
			if forPlay && snap.disabled[id] {
				return domain.GeneratedLevel{}, fmt.Errorf("%w: 关卡 %d 已停用", ErrNotFound, id)
			}
			gl.Waves = snap.waves[id]
			return gl, nil
		}
	}
	if len(snap.levels) == 0 {
		// 冷启动读库失败且无缓存：退回生成器，保证 /levels/:id 不 500。
		gl := domain.CachedLevel(id)
		return gl, nil
	}
	return domain.GeneratedLevel{}, fmt.Errorf("%w: 关卡 %d 不存在", ErrNotFound, id)
}

// PlayerLevel 是玩家侧 /levels/:id 的关卡详情入口。
func (s *Service) PlayerLevel(ctx context.Context, id int) (domain.GeneratedLevel, error) {
	if s.levelAuthority != nil {
		gl, err := s.levelAuthority.level(ctx, id)
		if err == nil {
			return gl, nil
		}
		if !errors.Is(err, ErrNotFound) {
			// 读库失败且无缓存：降级到生成器，保持 /levels/:id 不 500。
			return domain.CachedLevel(id), nil
		}
		return domain.GeneratedLevel{}, err
	}
	return domain.CachedLevel(id), nil
}

// PlayerLevelPlayable 是「玩家要进入某一关」的关卡入口（/levels/:id 与开战）：
// 与 PlayerLevel 同源，但运营停用的关卡返回 ErrNotFound。
//
// 读库失败时与 PlayerLevel 一样降级到生成器（绝不 500）：可用性优先，
// 只有「表里明确停用」才是确定性的拒绝。
func (s *Service) PlayerLevelPlayable(ctx context.Context, id int) (domain.GeneratedLevel, error) {
	if s.levelAuthority != nil {
		gl, err := s.levelAuthority.levelPlayable(ctx, id)
		if err == nil {
			return gl, nil
		}
		if !errors.Is(err, ErrNotFound) {
			return domain.CachedLevel(id), nil
		}
		return domain.GeneratedLevel{}, err
	}
	return domain.CachedLevel(id), nil
}

// InvalidatePlayerLevels 在后台关卡写 / 重新生成成功后调用，
// 让下一次玩家读立即重建表快照（D1 表权威的写后失效约定）。
func (s *Service) InvalidatePlayerLevels() {
	if s.levelAuthority != nil {
		s.levelAuthority.invalidate()
	}
}
