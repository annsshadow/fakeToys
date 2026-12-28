// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package seeder

// seeder 的集成测试。
//
// Run 的核心承诺是**幂等**：cmd/seed 会被运营反复执行，任何一次
// "upsert 写成了无条件 INSERT" 都会在第二次执行时炸掉（主键冲突），
// 或者更糟 —— 把玩家数据一起重置。所以这里的判据是：
//  1. 跑两次必须都成功，且两次的各类计数完全一致；
//  2. 库里实际行数与 SeedResult 一致（没有重复行）；
//  3. 关键内容真实落库（玩家路径依赖它们存在）。
//
// 与 store 包同理：在一次性 scratch 库上跑，不碰开发库。

import (
	"context"
	"fmt"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/store"
	"github.com/laiyipao/server/internal/testutil/scratchdb"
)

// 测试库 DSN：TEST_DATABASE_URL 可覆盖，缺省连本机管理库。
func testAdminDSN() string {
	if dsn := os.Getenv("TEST_DATABASE_URL"); dsn != "" {
		// 把业务库名换成系统库 postgres，用于 CREATE DATABASE
		if i := strings.LastIndex(dsn, "/"); i >= 0 {
			if j := strings.Index(dsn[i:], "?"); j >= 0 {
				return dsn[:i+1] + "postgres" + dsn[i+j:]
			}
			return dsn[:i+1] + "postgres"
		}
	}
	return "postgres://postgres@127.0.0.1:5432/postgres?sslmode=disable"
}

// withDBName 把 DSN 的库名段替换为 name（解析路径段，避免误伤用户名）。
func withDBName(dsn, name string) string {
	if i := strings.LastIndex(dsn, "/"); i >= 0 {
		if j := strings.Index(dsn[i+1:], "?"); j >= 0 {
			return dsn[:i+1] + name + dsn[i+1+j:]
		}
		return dsn[:i+1] + name
	}
	return dsn
}

// scratchPrefix 是本包一次性库的命名前缀。
// 改动必须同步登记到 scratchdb.Prefixes（见 scratchdb 的文档注释）。
const scratchPrefix = "laiyipao_seed_test_"

// TestMain 跑测试前清掉本包前缀下的残留库。
//
// 没有它，孤儿库会**累积**：单次跑测留下的孤儿让下一次跑测开始失败，
// 于是「跑得越多越红」。docs/laiyipao/audits/coverage-2026-09-28.md §6 记过这件事
// （曾残留 1049 个），但当时只做了一次性清理，没留下机制，必然复发。
func TestMain(m *testing.M) {
	if n, err := scratchdb.SweepPrefix(scratchPrefix); err != nil {
		fmt.Fprintf(os.Stderr, "[scratchdb] 清理残留库失败（不阻断）：%v\n", err)
	} else if n > 0 {
		fmt.Fprintf(os.Stderr, "[scratchdb] 已清理 %d 个残留测试库（前缀 %s）\n", n, scratchPrefix)
	}
	os.Exit(m.Run())
}

// scratchDSN 建一次性库并返回其 DSN（第 150 轮收敛到 internal/testutil/scratchdb）。
func scratchDSN(t *testing.T) string {
	t.Helper()
	return scratchdb.DSN(t, scratchPrefix)
}

// openScratch 打开一个已完成迁移的 scratch 库，返回连接池与其 DSN。
func openScratch(t *testing.T) (*pgxpool.Pool, string) {
	t.Helper()
	dsn := scratchDSN(t)
	ctx, cancel := context.WithTimeout(context.Background(), 120*time.Second)
	defer cancel()

	cfg := config.Load()
	cfg.DatabaseURL = dsn
	cfg.DBMaxConns = 4
	cfg.DBMinConns = 1
	db, err := store.Open(ctx, cfg)
	if err != nil {
		t.Skipf("scratch 库连不上，跳过：%v", err)
	}
	t.Cleanup(db.Close)
	if err := db.Migrate(ctx); err != nil {
		t.Fatalf("scratch 库迁移失败：%v", err)
	}
	return db.Pool.Raw(), dsn
}

func TestRunIsIdempotentAndComplete(t *testing.T) {
	pool, _ := openScratch(t)
	ctx := context.Background()

	first, err := Run(ctx, pool)
	if err != nil {
		t.Fatalf("首次 Run 失败：%v", err)
	}
	second, err := Run(ctx, pool)
	if err != nil {
		t.Fatalf("第二次 Run 失败 —— 幂等性被破坏（运营重复执行 cmd/seed 会炸）：%v", err)
	}

	// 两次计数必须一致：upsert 语义下重复执行不新增行
	if first != second {
		t.Fatalf("两次 Run 结果不一致：\n第一次 %+v\n第二次 %+v", first, second)
	}

	// 计数必须与内容表对齐 —— 这里的期望值来自 domain 真相源，
	// 写死 13/42 之类的数字会随内容增长变成假红。
	checks := []struct {
		name string
		want int
	}{
		{"enemies", len(domain.SeedEnemies)},
		{"skills", len(domain.SeedSkills) + len(domain.SeedCompositeSkills)},
		{"skill_recipes", len(domain.SeedRecipes)},
		{"equipment", len(domain.SeedEquipmentList)},
		{"gems", len(domain.SeedGems)},
		{"skins", len(domain.SeedSkins)},
		{"levels", domain.TotalLevels},
	}
	for _, c := range checks {
		var n int
		if err := pool.QueryRow(ctx, `SELECT COUNT(*) FROM `+c.name).Scan(&n); err != nil {
			t.Fatalf("数 %s 失败：%v", c.name, err)
		}
		if n != c.want {
			t.Errorf("%s 应有 %d 行（与 domain 内容表一致），实际 %d", c.name, c.want, n)
		}
	}

	// 其余计数只断言"非零"：种子内部自建的清单（签到/任务/商城/专精）
	// 没有导出为 domain 常量，断言具体数字会变成必须跟着内容改的脆测试。
	for name, got := range map[string]int{
		"sign_in_calendar": first.SignInDays,
		"tasks":            first.Tasks,
		"shop_items":       first.ShopItems,
		"mastery_nodes":    first.Mastery,
		"level_waves":      first.Waves,
	} {
		var n int
		if err := pool.QueryRow(ctx, `SELECT COUNT(*) FROM `+name).Scan(&n); err != nil {
			t.Fatalf("数 %s 失败：%v", name, err)
		}
		if n == 0 || got == 0 {
			t.Errorf("%s 落库 %d 行、SeedResult 记 %d —— 有一边是空的", name, n, got)
		}
		if n != got {
			t.Errorf("%s 落库 %d 行与 SeedResult %d 不一致", name, n, got)
		}
	}

	// keys 在当前版本只发不收：下架「钥匙串」而不是从表里删行，
	// 保留历史 user_purchases 的外键目标，同时不让新玩家花钻石买无用货币。
	var enabledKeyItems int
	if err := pool.QueryRow(ctx, `SELECT COUNT(*) FROM shop_items WHERE code = 'shop_keys' AND enabled`).Scan(&enabledKeyItems); err != nil {
		t.Fatalf("查钥匙串商品失败：%v", err)
	}
	if enabledKeyItems != 0 {
		t.Errorf("shop_keys 仍在售（enabled=%d 行）：keys 无消耗入口，不能卖钥匙串", enabledKeyItems)
	}

	// 兑换码路径不返回计数，但必须落库且未被用过
	var used int
	if err := pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM redeem_codes WHERE used_count <> 0`).Scan(&used); err != nil {
		t.Fatalf("查兑换码失败：%v", err)
	}
	if used != 0 {
		t.Errorf("种子兑换码不应带使用记录，实际 %d 条", used)
	}
}

// TestRunWavesMatchGeneratedLevel 锁一个历史踩过的坑：
// level_waves 必须与 domain 生成器输出逐关对齐。
// 少写一波，客户端拿 /levels/:id 的 wave_count 建局，打到一半没有刷怪数据。
func TestRunWavesMatchGeneratedLevel(t *testing.T) {
	pool, _ := openScratch(t)
	ctx := context.Background()
	if _, err := Run(ctx, pool); err != nil {
		t.Fatalf("Run 失败：%v", err)
	}

	for _, id := range []int{1, 25, 50, 100} {
		var want, got int
		if err := pool.QueryRow(ctx,
			`SELECT wave_count FROM levels WHERE id = $1`, id).Scan(&want); err != nil {
			t.Fatalf("读关卡 %d 失败：%v", id, err)
		}
		if err := pool.QueryRow(ctx,
			`SELECT COUNT(*) FROM level_waves WHERE level_id = $1`, id).Scan(&got); err != nil {
			t.Fatalf("读波次失败：%v", err)
		}
		if want != got {
			t.Errorf("关卡 %d：levels.wave_count=%d 但 level_waves=%d 行", id, want, got)
		}
	}
}

// TestRunFailsLoudWhenTargetMissing 覆盖每个 seed* 的写库失败分支。
//
// 手法：把目标表临时改名，让对应的 INSERT 必然失败，断言 Run 把错误
// 带出来（而不是静默吞掉继续跑）。**改回**后下一轮不受影响。
//
// 为什么值得逐一覆盖：Run 在一个事务里串 10 个 seeder，若某个分支把
// 错误吞了（或 return res 漏了 err），部分写入的库会被当成"种子完成"。
// 这些分支平时永远不会走 —— 正因为如此，出问题时没人见过它的样子。
func TestRunFailsLoudWhenTargetMissing(t *testing.T) {
	pool, _ := openScratch(t)
	ctx := context.Background()

	// 每个表名对应 Run 里第一个写它的 seeder。
	// enemy_element_resist 单列：同一 seeder 里敌人行写成功后抗性行写失败的分支。
	// level_waves 单列：关卡行写成功后波次行写失败的分支。
	targets := []string{
		"enemies", "enemy_element_resist", "skills", "skill_recipes",
		"equipment", "gems", "skins", "mastery_trees", "mastery_nodes",
		"levels", "level_waves", "sign_in_calendar", "tasks",
		"shop_items", "redeem_codes",
	}
	for _, tbl := range targets {
		t.Run(tbl, func(t *testing.T) {
			if _, err := pool.Exec(ctx, fmt.Sprintf(`ALTER TABLE %s RENAME TO %s_bak`, tbl, tbl)); err != nil {
				t.Fatalf("改名 %s 失败：%v", tbl, err)
			}
			_, runErr := Run(ctx, pool)
			// 无论断言成败都必须把表改回来，否则污染后续轮次
			if _, err := pool.Exec(ctx, fmt.Sprintf(`ALTER TABLE %s_bak RENAME TO %s`, tbl, tbl)); err != nil {
				t.Fatalf("改回 %s 失败：%v", tbl, err)
			}
			if runErr == nil {
				t.Errorf("表 %s 缺失时 Run 应报错，实际静默成功 —— 有分支吞了错误", tbl)
			}
		})
	}

	// 收尾验证：全部改回后 Run 必须恢复幂等成功，
	// 证明"改名-改回"没有在库里留下半残状态。
	if _, err := Run(ctx, pool); err != nil {
		t.Fatalf("恢复后 Run 应成功：%v", err)
	}
}

// TestRunFailsWhenPoolClosed 覆盖 Run 的事务开启失败分支。
func TestRunFailsWhenPoolClosed(t *testing.T) {
	pool, dsn := openScratch(t)

	// 独立开一个池再关掉：不影响主池
	closed, err := pgxpool.New(context.Background(), dsn)
	if err != nil {
		t.Skipf("开池失败，跳过：%v", err)
	}
	closed.Close()

	if _, err := Run(context.Background(), closed); err == nil {
		t.Error("连接池已关闭时 Run 应报 begin 错误")
	}
	_ = pool
}

// TestRunFailsLoudWhenCommitFails 覆盖 Run 的 Commit 失败分支（seed.go:74-76）。
//
// 这条分支无法用"改表名让 INSERT 失败"构造：任一 INSERT 失败都会在 Commit
// 之前提前 return，永远走不到 Commit。手法是装一个**延迟约束触发器**：
// 它在每次向 enemies 插入时排队，但直到 COMMIT 才真正执行并 RAISE。
// 于是 10 个 seeder 全部写入成功、事务却在 Commit 阶段炸开 ——
// 正是"全写完但提交失败"的唯一真实形态。
//
// 意义：若有人把 `if err := tx.Commit(...); err != nil` 写成忽略返回值，
// 一次提交失败会被当成"种子成功"，而库里其实什么都没落。本测试钉住它。
func TestRunFailsLoudWhenCommitFails(t *testing.T) {
	pool, _ := openScratch(t)
	ctx := context.Background()

	// 延迟约束触发器：INSERT 时排队，COMMIT 时 RAISE。建在 enemies 上
	// —— 它是 Run 里第一个写入的表，保证事务内一定产生排队事件。
	if _, err := pool.Exec(ctx, `
		CREATE OR REPLACE FUNCTION seed_test_commit_boom() RETURNS trigger
		AS $fn$ BEGIN RAISE EXCEPTION 'commit 阶段故意失败'; END; $fn$ LANGUAGE plpgsql`); err != nil {
		t.Fatalf("建触发器函数失败：%v", err)
	}
	if _, err := pool.Exec(ctx, `
		CREATE CONSTRAINT TRIGGER seed_test_commit_fail
		AFTER INSERT ON enemies DEFERRABLE INITIALLY DEFERRED
		FOR EACH ROW EXECUTE FUNCTION seed_test_commit_boom()`); err != nil {
		t.Fatalf("建延迟触发器失败：%v", err)
	}

	_, runErr := Run(ctx, pool)
	if runErr == nil {
		t.Fatal("Commit 阶段失败时 Run 必须报错，实际静默成功")
	}
	if !strings.Contains(runErr.Error(), "commit") {
		t.Errorf("错误应说明是提交失败（commit: ...），实际 %v", runErr)
	}

	// 摘掉触发器后 Run 必须恢复成功 —— 证明失败只来自 Commit，
	// 且回滚干净、没有半残写入残留。
	if _, err := pool.Exec(ctx, `DROP TRIGGER seed_test_commit_fail ON enemies`); err != nil {
		t.Fatalf("摘触发器失败：%v", err)
	}
	if _, err := Run(ctx, pool); err != nil {
		t.Fatalf("摘掉触发器后 Run 应成功：%v", err)
	}
}
