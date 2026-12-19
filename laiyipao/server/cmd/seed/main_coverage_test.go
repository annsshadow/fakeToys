// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package main

// main() 的覆盖：它只负责打印与 os.Exit，因此只能在**子进程**里执行。
//
// 判据不是「子进程能跑」，而是：
//   - 成功路径的输出报告来自真实 run() 的计数（写入完成 + 关卡/商城行）；
//   - 失败路径以非零码退出并打印 FATAL（而不是吞掉错误继续打印报告）。
//
// ⚠️ 子进程必须**不能**继承 TEST_DATABASE_URL：子进程的 TestMain 会跑
// scratchdb.SweepPrefix，把父测试正持有的 laiyipao_seedcmd_test_* 库删掉
// （实测：FATAL: database "laiyipao_seedcmd_test_33424_1" does not exist）。
// 所以子进程指向基础测试库，并且只带 DATABASE_URL。

import (
	"context"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"
)

// seedMainHelper 是子进程入口：环境变量置位时执行真正的 main()。
func TestSeedMainHelper(t *testing.T) {
	if os.Getenv("T285_SEED_MAIN") != "1" {
		// [SKIP 分类：真不支持] 这是测试二进制的子进程入口（main() 有 os.Exit），
		// 只能由 TestSeedMainSubprocess 以 T285_SEED_MAIN=1 拉起；父进程直接跑必然跳过。
		t.Skip("仅作为 TestSeedMainSubprocess 的子进程入口")
	}
	main()
}

// envWithout 返回去掉指定键后的环境（键名大小写不敏感，Windows 同义）。
func envWithout(keys ...string) []string {
	drop := map[string]bool{}
	for _, k := range keys {
		drop[strings.ToUpper(k)] = true
	}
	out := make([]string, 0, len(os.Environ()))
	for _, kv := range os.Environ() {
		if i := strings.IndexByte(kv, '='); i > 0 && drop[strings.ToUpper(kv[:i])] {
			continue
		}
		out = append(out, kv)
	}
	return out
}

// baseTestDSN 返回可用的基础测试库 DSN；连不上就 Skip。
func baseTestDSN(t *testing.T) string {
	t.Helper()
	dsn := os.Getenv("TEST_DATABASE_URL")
	if dsn == "" {
		dsn = "postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable"
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	pool, err := pgxpool.New(ctx, dsn)
	if err != nil {
		// [SKIP 分类：环境守卫] 基础测试库 TEST_DATABASE_URL 不可用时跳过；
		// 无「已建好库」前提，无库=本机没条件跑 DB 用例。带库时必然不跳过（已实测）。
		t.Skipf("无可用测试数据库，跳过：%v", err)
	}
	defer pool.Close()
	if err := pool.Ping(ctx); err != nil {
		// [SKIP 分类：环境守卫] 同上：基础测试库 Ping 失败=环境不具备。
		t.Skipf("测试数据库不可达，跳过：%v", err)
	}
	return dsn
}

func TestSeedMainSubprocess(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 180*time.Second)
	defer cancel()
	dsn := baseTestDSN(t)

	cmd := exec.CommandContext(ctx, os.Args[0], "-test.run=TestSeedMainHelper")
	cmd.Env = append(envWithout("TEST_DATABASE_URL"), "T285_SEED_MAIN=1", "DATABASE_URL="+dsn)
	out, err := cmd.CombinedOutput()
	if err != nil {
		t.Fatalf("子进程失败：%v\n%s", err, out)
	}
	for _, want := range []string{"写入完成：", "关卡", "商城"} {
		if !strings.Contains(string(out), want) {
			t.Errorf("输出缺少 %q：\n%s", want, out)
		}
	}
}

func TestSeedMainSubprocessFatal(t *testing.T) {
	cmd := exec.Command(os.Args[0], "-test.run=TestSeedMainHelper")
	cmd.Env = append(envWithout("TEST_DATABASE_URL"), "T285_SEED_MAIN=1", "DATABASE_URL=::bad dsn::")
	out, err := cmd.CombinedOutput()
	if err == nil {
		t.Fatalf("坏 DSN 时 main 应以非零码退出：\n%s", out)
	}
	if !strings.Contains(string(out), "FATAL:") {
		t.Errorf("失败应打印 FATAL：\n%s", out)
	}
}
