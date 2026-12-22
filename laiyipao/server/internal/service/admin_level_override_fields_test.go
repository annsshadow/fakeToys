// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"reflect"
	"strconv"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// t927：AdminUpdateLevel 白名单里除 difficulty 之外的字段，逐个做
// 「预热缓存 → 后台改 → 回执 / PlayerLevel / LoadGameConfig 都读到新值」。
//
// 为什么必须预热：缓存为空时即使写后不失效，首读也会穿透到库里，
// 断言照样绿。t913 已在 difficulty 上演示过这一点，这里沿用同一模式。
//
// 不在此列的字段：
//   - difficulty：admin_level_difficulty_override_test.go（t913）。
//   - wave_count：只是表头，玩家侧波次以 level_waves 为准，
//     由 level_wave_count_authority_test.go 与 regenerate_levels_test.go 覆盖。
func TestAdminUpdateLevelWhitelistedFieldsReachPlayerAfterCacheWarm(t *testing.T) {
	mustLevelOne := func(t *testing.T, cfg GameConfig) domain.LevelSummary {
		t.Helper()
		for _, l := range cfg.Levels {
			if l.ID == 1 {
				return l
			}
		}
		t.Fatalf("/config 里没有第 1 关（共 %d 关）", len(cfg.Levels))
		return domain.LevelSummary{}
	}

	cases := []struct {
		field string
		patch map[string]any
		// check 用回执、玩家详情、/config 摘要三处交叉验证。
		check func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig)
	}{
		{
			field: "name",
			patch: map[string]any{"name": "预热后改名"},
			check: func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig) {
				const want = "预热后改名"
				if sum := mustLevelOne(t, cfg); row.Name != want || gl.Name != want || sum.Name != want {
					t.Errorf("name 未三处一致：回执=%q 玩家=%q 配置=%q", row.Name, gl.Name, sum.Name)
				}
			},
		},
		{
			field: "seed",
			patch: map[string]any{"seed": "9876543210123"},
			check: func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig) {
				const want int64 = 9876543210123
				sum := mustLevelOne(t, cfg)
				if row.Seed != strconv.FormatInt(want, 10) || gl.Seed != want || sum.Seed != want {
					t.Errorf("seed 未三处一致：回执=%q 玩家=%d 配置=%d", row.Seed, gl.Seed, sum.Seed)
				}
			},
		},
		{
			field: "base_hp",
			patch: map[string]any{"base_hp": float64(54321)},
			check: func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig) {
				const want int64 = 54321
				sum := mustLevelOne(t, cfg)
				if row.BaseHP != want || gl.BaseHP != want || sum.BaseHP != want {
					t.Errorf("base_hp 未三处一致：回执=%d 玩家=%d 配置=%d", row.BaseHP, gl.BaseHP, sum.BaseHP)
				}
			},
		},
		{
			field: "energy_cost",
			patch: map[string]any{"energy_cost": float64(23)},
			check: func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig) {
				const want = 23
				sum := mustLevelOne(t, cfg)
				if row.EnergyCost != want || gl.EnergyCost != want || sum.EnergyCost != want {
					t.Errorf("energy_cost 未三处一致：回执=%d 玩家=%d 配置=%d", row.EnergyCost, gl.EnergyCost, sum.EnergyCost)
				}
			},
		},
		{
			field: "star_targets",
			patch: map[string]any{"star_targets": []any{float64(111), float64(222), float64(333)}},
			check: func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig) {
				want := []int64{111, 222, 333}
				sum := mustLevelOne(t, cfg)
				if !reflect.DeepEqual(row.StarTargets, want) ||
					!reflect.DeepEqual(gl.StarTargets, want) ||
					!reflect.DeepEqual(sum.StarTargets, want) {
					t.Errorf("star_targets 未三处一致：回执=%v 玩家=%v 配置=%v",
						row.StarTargets, gl.StarTargets, sum.StarTargets)
				}
			},
		},
		{
			field: "terrain_config",
			patch: map[string]any{"terrain_config": []any{
				map[string]any{"kind": "oil_drum", "x": float64(100), "y": float64(200), "param": float64(30)},
			}},
			check: func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig) {
				want := []domain.TerrainPlacement{{Kind: "oil_drum", X: 100, Y: 200, Param: 30}}
				sum := mustLevelOne(t, cfg)
				if !reflect.DeepEqual(row.TerrainConfig, want) ||
					!reflect.DeepEqual(gl.Terrain, want) ||
					!reflect.DeepEqual(sum.Terrain, want) {
					t.Errorf("terrain_config 未三处一致：回执=%v 玩家=%v 配置=%v",
						row.TerrainConfig, gl.Terrain, sum.Terrain)
				}
			},
		},
		{
			field: "is_boss",
			patch: map[string]any{"is_boss": true},
			check: func(t *testing.T, row AdminLevelView, gl domain.GeneratedLevel, cfg GameConfig) {
				sum := mustLevelOne(t, cfg)
				if !row.IsBoss || !gl.IsBoss || !sum.IsBoss {
					t.Errorf("is_boss 未三处一致：回执=%v 玩家=%v 配置=%v", row.IsBoss, gl.IsBoss, sum.IsBoss)
				}
			},
		},
		{
			field: "enabled",
			patch: map[string]any{"enabled": false},
			// 停用是「从 /config 消失」，不是在摘要里改值；在途的 PlayerLevel
			// 仍必须可读（上面已断言不报错）。
			check: func(t *testing.T, row AdminLevelView, _ domain.GeneratedLevel, cfg GameConfig) {
				if row.Enabled {
					t.Error("回执 enabled 仍为 true")
				}
				for _, l := range cfg.Levels {
					if l.ID == 1 {
						t.Errorf("停用后 /config 仍含第 1 关：%+v", l)
					}
				}
			},
		},
	}

	for _, c := range cases {
		t.Run(c.field, func(t *testing.T) {
			ts := openScratchService(t)
			ctx := context.Background()

			// 预热：让缓存持有旧快照，后面的断言才能咬住「写后失效」。
			if _, err := ts.PlayerLevel(ctx, 1); err != nil {
				t.Fatalf("预热 PlayerLevel(1) 失败：%v", err)
			}
			if cfg := ts.LoadGameConfig(ctx); len(cfg.Levels) == 0 {
				t.Fatal("预热 /config 为空")
			}

			row, err := ts.AdminUpdateLevel(ctx, 1, c.patch)
			if err != nil {
				t.Fatalf("AdminUpdateLevel(%s) 失败：%v", c.field, err)
			}
			gl, err := ts.PlayerLevel(ctx, 1)
			if err != nil {
				t.Fatalf("写后 PlayerLevel(1) 失败：%v", err)
			}
			c.check(t, row, gl, ts.LoadGameConfig(ctx))
		})
	}
}

// TestAdminUpdateLevelTerrainConfigMustMatchReadContract 钉住写入口与读路径的
// 形状契约：load() 把 terrain_config 反序列化成 []domain.TerrainPlacement，
// 若后台放过 {"kind":123} 或 x=1.5 这类形状，整张关卡表都会读失败。
func TestAdminUpdateLevelTerrainConfigMustMatchReadContract(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	before, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("改前 PlayerLevel(1) 失败：%v", err)
	}

	bad := map[string]map[string]any{
		"kind 非字符串": {"kind": float64(123), "x": float64(1), "y": float64(2), "param": float64(3)},
		"坐标非整数":     {"kind": "oil_drum", "x": 1.5, "y": float64(2), "param": float64(3)},
	}
	for name, elem := range bad {
		t.Run(name, func(t *testing.T) {
			_, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"terrain_config": []any{elem}})
			if !errors.Is(err, ErrBadInput) {
				t.Fatalf("读不出来的地形应被拒绝（ErrBadInput），实际：%v", err)
			}
		})
	}

	// 拒绝之后整表仍可读：坏形状没有落库。
	after, err := ts.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("拒绝后 PlayerLevel(1) 失败：%v", err)
	}
	if !reflect.DeepEqual(before.Terrain, after.Terrain) {
		t.Errorf("被拒绝的写入改动了地形：改前=%v 改后=%v", before.Terrain, after.Terrain)
	}
}
