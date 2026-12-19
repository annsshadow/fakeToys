// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"strconv"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// R9 收尾（D1 表权威）：seed 是 levels 表的可覆盖字段（load() 里 0 回退生成器）。
// 合并优先级必须在所有玩家下发路径一致：/config.levels[].seed 与 /levels/:id.seed
// 走 Summarize / 原始 GeneratedLevel，都是表值；但 NewLevelResp（battle token / 回放）
// 曾无条件按关卡 ID 重推 seed，丢弃表覆盖值 —— 同一关在三处报不同种子。
// 本测试钉住：表值 → NewLevelResp.seed_str（先红后绿）。
func TestTableSeedOverrideReachesPlayerResp(t *testing.T) {
	const customSeed int64 = 1357924680 // 刻意不同于 GenerateLevel(1) 的 ID 派生 seed
	g := domain.GenerateLevel(1)
	if g.Seed == customSeed {
		t.Fatal("测试种子不能与生成器默认相同，否则断言失去意义")
	}
	g.Seed = customSeed
	f := &tableAuthorityFake{
		rows: []generatedLevelRow{{GeneratedLevel: g, Enabled: true, UpdatedAt: time.Unix(0, 0)}},
		ttl:  time.Minute,
	}
	gl, err := fakeCache(f).level(context.Background(), 1)
	if err != nil {
		t.Fatalf("level: %v", err)
	}
	if gl.Seed != customSeed {
		t.Fatalf("load() 丢失表 seed：got %d want %d", gl.Seed, customSeed)
	}
	resp := NewLevelResp(gl)
	if resp.Seed != 0 {
		t.Errorf("数字形态 seed 必须清零（JS 精度），实际 %d", resp.Seed)
	}
	if want := strconv.FormatInt(customSeed, 10); resp.SeedStr != want {
		t.Errorf("seed_str 必须来自表覆盖值 %q，实际 %q（按 ID 重推会拿到 %q）",
			want, resp.SeedStr, strconv.FormatInt(levelSeedOf(gl), 10))
	}
}

// NULL/0 语义：levels.seed 为 0 时 load() 回退生成器；
// 即使 NewLevelResp 直接收到 Seed=0 的 level（防御路径），也必须回退到生成器 seed 而非 "0"。
func TestNewLevelRespSeedZeroFallsBackToGenerator(t *testing.T) {
	gl := domain.GenerateLevel(1)
	gl.Seed = 0
	resp := NewLevelResp(gl)
	want := strconv.FormatInt(levelSeedOf(gl), 10)
	if resp.SeedStr != want {
		t.Errorf("Seed=0 应回退生成器 seed_str=%q，实际 %q", want, resp.SeedStr)
	}
	if resp.Seed != 0 {
		t.Errorf("数字形态 seed 必须清零，实际 %d", resp.Seed)
	}
}
