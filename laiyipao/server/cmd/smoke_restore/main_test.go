// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package main

// 演练工具的第一批测试。
//
// 重点不是「能跑」，而是**与线上同源**：smoke_restore 用来验证恢复库，
// 它自己读错了关卡来源时，结论会反过来（健康的库被判失败，或者
// 用一份与结算面不同的数据算出一个恰好被接受的哈希）。

import (
	"context"
	"encoding/json"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/seeder"
	"github.com/laiyipao/server/internal/service"
	"github.com/laiyipao/server/internal/store"
	"github.com/laiyipao/server/internal/testutil/scratchdb"
)

// smokeScratchPrefix 是本包一次性库的命名前缀。
const smokeScratchPrefix = "laiyipao_smoke_test_"

// openSmokeScratch 建一次性库（迁移 + 种子）并返回池与 Service。
func openSmokeScratch(t *testing.T) (*pgxpool.Pool, *service.Service) {
	t.Helper()
	dsn := scratchdb.DSN(t, smokeScratchPrefix)
	ctx, cancel := context.WithTimeout(context.Background(), 180*time.Second)
	defer cancel()

	cfg := config.Load()
	cfg.DatabaseURL = dsn
	cfg.DBMaxConns = 4
	cfg.DBMinConns = 1

	db, err := store.Open(ctx, cfg)
	if err != nil {
		t.Fatalf("scratch 库连不上（dsn 由 scratchdb.DSN 建好，连不上是真故障）：%v", err)
	}
	t.Cleanup(db.Close)
	if err := db.Migrate(ctx); err != nil {
		t.Fatalf("迁移失败：%v", err)
	}
	if _, err := seeder.Run(ctx, db.Pool.Raw()); err != nil {
		t.Fatalf("种子失败：%v", err)
	}
	return db.Pool.Raw(), service.New(db, cfg)
}

// TestReplayHashUsesTableAuthority：重放用的关卡必须来自 levels/level_waves，
// 而不是纯生成器。
//
// 为什么：/levels/:id、开战与结算都读表（D1 表权威）。运营在后台改过关卡之后
// （这里改第 1 关第一波的刷怪数量），按生成器重放得到的哈希与结算面的期望值
// 不同，恢复库明明正常，演练却会报「结算失败」。
func TestReplayHashUsesTableAuthority(t *testing.T) {
	pool, svc := openSmokeScratch(t)
	ctx := context.Background()

	tp, err := svc.GuestLogin(ctx, "", "smoke-drill")
	if err != nil {
		t.Fatalf("游客登录失败：%v", err)
	}
	bt, err := svc.StartBattle(ctx, tp.User.ID, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}

	// 运营改表：第 1 关第 0 波的刷怪数量 +1。表内容从此不等于纯生成器。
	if _, err := pool.Exec(ctx, `
		UPDATE level_waves
		   SET spawns = jsonb_set(spawns, '{0,count}',
		                          to_jsonb(((spawns->0->>'count')::int + 1)))
		 WHERE level_id = 1 AND wave_index = 0`); err != nil {
		t.Fatalf("改波次失败：%v", err)
	}
	svc.InvalidatePlayerLevels()

	s := &smoke{ctx: ctx, pool: pool, svc: svc}
	picks := []int{0, 1, -1}
	got, err := s.replayHash(bt.TokenID, picks)
	if err != nil {
		t.Fatalf("replayHash 失败：%v", err)
	}

	// 独立算期望：表权威关卡 + 同一构筑/种子/选牌。
	gl, err := svc.PlayerLevel(ctx, 1)
	if err != nil {
		t.Fatalf("读关卡失败：%v", err)
	}
	gen := domain.GenerateLevel(1)
	if gl.TotalEnemies() == gen.TotalEnemies() && gl.Waves[0].Spawns[0].Count == gen.Waves[0].Spawns[0].Count {
		t.Fatal("改表没有生效或表与生成器本来就相同，用例前提不成立")
	}
	build, err := svc.LoadBuildSnapshot(ctx, tp.User.ID)
	if err != nil {
		t.Fatalf("读构筑失败：%v", err)
	}
	raw, err := json.Marshal(build)
	if err != nil {
		t.Fatalf("构筑序列化失败：%v", err)
	}
	var bs domain.BuildSnapshot
	if err := json.Unmarshal(raw, &bs); err != nil {
		t.Fatalf("构筑解码失败：%v", err)
	}
	var seed string
	if err := pool.QueryRow(ctx,
		`SELECT seed FROM battle_tokens WHERE id = $1`, bt.TokenID).Scan(&seed); err != nil {
		t.Fatalf("读种子失败：%v", err)
	}
	out := domain.Replay(gl, bs, seed, picks, "",
		domain.EnemiesByID(), domain.SkillsByID(), domain.DefaultScoreRules())
	if out.Err != nil {
		t.Fatalf("表权威重放失败：%v", out.Err)
	}
	if got != out.ComputedHash {
		t.Fatalf("replayHash=%s，表权威期望=%s —— 演练用了纯生成器（运营改表后会误报失败）",
			got, out.ComputedHash)
	}
}
