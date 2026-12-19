// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package main

// cmd/api 启动路径的覆盖：run 的装配/错误分支、reloadConfig、startPprof。
//
// main_test.go 只覆盖 buildApp 与 shutdownGrace。run 本身是进程级入口，
// 但它的**每一步失败**都是可断言的普通错误返回；成功监听那一小段
// （等信号再退出）是唯一不可在测试里收尾的部分。

import (
	"context"
	"fmt"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/laiyipao/server/internal/config"
)

// requireTestDSN 返回可用的测试库 DSN；连不上就 Skip（与 main_test.go 同口径）。
func requireTestDSN(t *testing.T) string {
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

// freeAddr 拿一个当前空闲的回环地址（先占后放）。
func freeAddr(t *testing.T) string {
	t.Helper()
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatalf("找空闲端口失败：%v", err)
	}
	addr := ln.Addr().String()
	ln.Close()
	return addr
}

// occupiedAddr 占住一个端口并返回地址 + 监听器（调用方负责 Close）。
// 用来让 run 的最后一步 app.Listen 必然失败，从而在不真的常驻的情况下走完启动路径。
func occupiedAddr(t *testing.T) (string, net.Listener) {
	t.Helper()
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatalf("占端口失败：%v", err)
	}
	return ln.Addr().String(), ln
}

// waitHTTP200 轮询到 URL 返回 200 或超时。
func waitHTTP200(t *testing.T, target string, timeout time.Duration) {
	t.Helper()
	deadline := time.Now().Add(timeout)
	var lastErr error
	for time.Now().Before(deadline) {
		resp, err := http.Get(target)
		if err == nil {
			resp.Body.Close()
			if resp.StatusCode == http.StatusOK {
				return
			}
			lastErr = nil
		} else {
			lastErr = err
		}
		time.Sleep(20 * time.Millisecond)
	}
	t.Fatalf("等待 %s 返回 200 超时：%v", target, lastErr)
}

// writeConfigFile 写一份扁平 JSON 配置文件并返回路径。
func writeConfigFile(t *testing.T, content string) string {
	t.Helper()
	p := filepath.Join(t.TempDir(), "config.json")
	if err := os.WriteFile(p, []byte(content), 0o600); err != nil {
		t.Fatalf("写配置文件失败：%v", err)
	}
	return p
}

// ---- reloadConfig ----

func TestReloadConfigRequiresConfigFile(t *testing.T) {
	t.Setenv("CONFIG_FILE", "")
	err := reloadConfig(nil)
	if err == nil || !strings.Contains(err.Error(), "CONFIG_FILE") {
		t.Fatalf("未设置 CONFIG_FILE 时应明确报错，实际：%v", err)
	}
}

func TestReloadConfigInvalidFileKeepsOverlay(t *testing.T) {
	t.Setenv("CONFIG_FILE", writeConfigFile(t, "{not json"))
	if err := reloadConfig(nil); err == nil {
		t.Fatal("坏配置应报错")
	}
	if got := config.OverlaySnapshot(); got != nil {
		t.Fatalf("解析失败不应留下覆盖层：%v", got)
	}
}

func TestReloadConfigAppliesOverlayAndSnapshot(t *testing.T) {
	svc := testService(t)
	t.Cleanup(func() { config.ApplyOverlay(nil) })
	t.Setenv("CONFIG_FILE", writeConfigFile(t, `{"DASHBOARD_CACHE_TTL":"31s","LEADERBOARD_CACHE_TTL":"7s"}`))

	if err := reloadConfig(svc); err != nil {
		t.Fatalf("reloadConfig 失败：%v", err)
	}
	if got := svc.Cfg().DashboardCacheTTL; got != 31*time.Second {
		t.Errorf("服务快照未更新：DASHBOARD_CACHE_TTL=%s，期望 31s", got)
	}
	if got := svc.Cfg().LeaderboardCacheTTL; got != 7*time.Second {
		t.Errorf("服务快照未更新：LEADERBOARD_CACHE_TTL=%s，期望 7s", got)
	}
}

// TestReloadConfigRollsBackOverlayWhenLoadPanics：
// prod 下缺 JWT_SECRET 会让 config.Load panic；重载必须 recover 成错误并
// 把覆盖层回滚到上一次成功的版本，而不是打死进程或留下半生效配置。
func TestReloadConfigRollsBackOverlayWhenLoadPanics(t *testing.T) {
	t.Cleanup(func() { config.ApplyOverlay(nil) })
	prev := config.OverlaySnapshot()
	t.Setenv("APP_ENV", "prod")
	t.Setenv("JWT_SECRET", "")
	t.Setenv("BOOTSTRAP_ADMIN_PASS", "prod-guard-test-pass")
	t.Setenv("CONFIG_FILE", writeConfigFile(t, `{"DASHBOARD_CACHE_TTL":"33s"}`))

	err := reloadConfig(nil)
	if err == nil || !strings.Contains(err.Error(), "已回滚") {
		t.Fatalf("prod 缺 JWT_SECRET 时应 recover 成「已回滚」错误，实际：%v", err)
	}
	if got := config.OverlaySnapshot(); len(got) != len(prev) {
		t.Fatalf("覆盖层未回滚：%v（期望 %v）", got, prev)
	}
}

// ---- run 的错误分支 ----

func TestRunRejectsRelativeInstanceLock(t *testing.T) {
	t.Setenv("CONFIG_FILE", "")
	t.Setenv("SINGLE_INSTANCE_LOCK", "relative.lock")
	err := run()
	if err == nil || !strings.Contains(err.Error(), "必须是绝对路径") {
		t.Fatalf("相对锁路径应被拒绝，实际：%v", err)
	}
}

// TestRunRejectsInstanceLockOnWindows：Windows 没有 flock 实现，
// 配了锁就必须 fail loud（不能静默假装上了锁）。Linux 上这把锁是可用的，
// 对应路径由 single_instance_test.go（!windows）覆盖。
func TestRunRejectsInstanceLockOnWindows(t *testing.T) {
	if runtime.GOOS != "windows" {
		// [SKIP 分类：真不支持] 该分支依赖 Windows 无 flock 的实现差异；
		// 当前平台行为不同，Linux 侧由 single_instance_test.go(!windows) 覆盖等价不变量。
		t.Skip("Windows 专属分支；Linux 的加锁行为由 single_instance_test.go 覆盖")
	}
	t.Setenv("CONFIG_FILE", "")
	t.Setenv("SINGLE_INSTANCE_LOCK", filepath.Join(t.TempDir(), "instance.lock"))
	err := run()
	if err == nil || !strings.Contains(err.Error(), "单实例") {
		t.Fatalf("Windows 上配置单实例锁应 fail loud，实际：%v", err)
	}
}

func TestRunReportsDatabaseConnectFailure(t *testing.T) {
	t.Setenv("CONFIG_FILE", "")
	t.Setenv("SINGLE_INSTANCE_LOCK", "")
	// 回环上的关闭端口：连接必然被拒，且不必等超时。
	t.Setenv("DATABASE_URL", "postgres://postgres:scratch@127.0.0.1:1/laiyipao?sslmode=disable")
	err := run()
	if err == nil || !strings.Contains(err.Error(), "连接数据库") {
		t.Fatalf("连库失败应带「连接数据库」前缀，实际：%v", err)
	}
}

// TestRunReportsBootstrapAdminFailure：库能连上但没有表 → 引导管理员失败。
// 指向维护库 postgres（从不迁移），并关掉启动迁移。
func TestRunReportsBootstrapAdminFailure(t *testing.T) {
	dsn := requireTestDSN(t)
	u, err := url.Parse(dsn)
	if err != nil {
		t.Fatalf("解析 DSN 失败：%v", err)
	}
	u.Path = "/postgres"
	addr, ln := occupiedAddr(t)
	defer ln.Close()

	t.Setenv("CONFIG_FILE", "")
	t.Setenv("SINGLE_INSTANCE_LOCK", "")
	t.Setenv("DATABASE_URL", u.String())
	t.Setenv("MIGRATIONS_ON_BOOT", "false")
	t.Setenv("ADDR", addr)
	err = run()
	if err == nil || !strings.Contains(err.Error(), "引导管理员") {
		t.Fatalf("空库上引导管理员应失败，实际：%v", err)
	}
}

// TestRunWiresStartupThenFailsOnBusyPort 走完启动装配的直线路径：
// CONFIG_FILE 覆盖层、限流缩放、玩家测试账号、pprof 独立端口，
// 最后让 app.Listen 撞上已占端口而返回。
//
// 唯一不在本用例里的就是「成功监听后等信号优雅退出」那一段。
func TestRunWiresStartupThenFailsOnBusyPort(t *testing.T) {
	dsn := requireTestDSN(t)
	addr, ln := occupiedAddr(t)
	defer ln.Close()
	pprofAddr := freeAddr(t)
	t.Cleanup(func() { config.ApplyOverlay(nil) })

	t.Setenv("CONFIG_FILE", writeConfigFile(t, `{"DASHBOARD_CACHE_TTL":"29s"}`))
	t.Setenv("SINGLE_INSTANCE_LOCK", "")
	t.Setenv("DATABASE_URL", dsn)
	t.Setenv("MIGRATIONS_ON_BOOT", "false")
	t.Setenv("ADDR", addr)
	t.Setenv("PPROF_ADDR", pprofAddr)
	t.Setenv("PLAYER_LOGIN_REQUIRED", "true")
	t.Setenv("RATE_LIMIT_SCALE", "2")
	t.Setenv("BOOTSTRAP_ADMIN_USER", fmt.Sprintf("t285_admin_%d", os.Getpid()))
	t.Setenv("BOOTSTRAP_ADMIN_PASS", "t285-admin-pass")

	err := run()
	if err == nil || !strings.Contains(err.Error(), "监听") {
		t.Fatalf("端口被占时应返回「监听」错误，实际：%v", err)
	}
	// startPprof 的独立 server 必须真的起来了（它的 goroutine 是启动路径的一部分）。
	waitHTTP200(t, "http://"+pprofAddr+"/debug/pprof/", 5*time.Second)
}
