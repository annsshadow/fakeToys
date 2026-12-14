// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// cmd/api 单实例启动锁（C18 准备）。
//
// ## 为什么需要
//
// 当前服务把进程内状态当作全局真相：进程内限流计数（middleware.go 的 perIPLimiter /
// globalLimiter）、看板缓存、聚合统计都只在本进程有效；结算也假设只有一台在写。
// 一旦误启第二个实例（或滚动发布时新旧实例重叠），实际限流额度变成 N×副本数，
// 两份进程内缓存各算各的，结算可能双主写库 —— 这些都不在现有代码的防御范围内。
//
// roadmap §4 明确写「单实例够用，提前做是过度工程」，所以这里**不是**强制单实例，
// 而是一个默认关闭、显式开启的启动守卫：部署方自己的拓扑由自己负责。
// 开启后，文件锁保证同一路径上同一时刻只有一个实例持有锁；进程退出（正常或崩溃）
// 时 OS 自动释放，不会留下需要人工清理的陈旧锁。
//
// ## 可移植性
//
// 用 build tag 分两个实现：
//   - single_instance_unix.go：flock（Linux/macOS，syscall.Flock）
//   - single_instance_windows.go：无锁实现，返回明确的错误 —— Windows 不是
//     本服务的部署目标（部署文档只给 Linux systemd），不静默假装锁成功。
//
// ## 用法（零真值、纯占位符）
//
//   SINGLE_INSTANCE_LOCK=/var/lock/<YOUR_SERVICE_NAME>.lock  # 值由部署环境注入
//
// 未设置时完全不放锁，行为与今天一致；设置为空/空格等同于未设置。
package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

const singleInstanceLockEnv = "SINGLE_INSTANCE_LOCK"

// errSingleInstanceHeld 表示锁已被另一活着的实例持有。
var errSingleInstanceHeld = errors.New("已有实例持有启动锁（或该锁文件已被占用）")

// instanceLock 是已持有的启动锁。调用方必须在服务退出时执行 Close()
// （defer 即可），进程崩溃时由 OS 自动释放。
type instanceLock struct {
	file *os.File
	path string
}

// acquireInstanceLock 读取 SINGLE_INSTANCE_LOCK 并尝试加锁。
// 未设置（或仅空白）时返回 (nil, nil) —— 表示守卫关闭，调用方无需做任何事。
// 锁文件所在目录不存在或不可写时 fail loud：配置写了锁却静默跳过守卫更危险。
func acquireInstanceLock() (*instanceLock, error) {
	raw := os.Getenv(singleInstanceLockEnv)
	path := strings.TrimSpace(raw)
	if path == "" {
		return nil, nil
	}
	if !filepath.IsAbs(path) {
		return nil, fmt.Errorf("%s 必须是绝对路径（阻止相对路径在启动时 cwd 变化导致锁失效）: %q", singleInstanceLockEnv, path)
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return nil, fmt.Errorf("创建启动锁目录: %w", err)
	}
	f, err := os.OpenFile(path, os.O_CREATE|os.O_RDWR, 0o600)
	if err != nil {
		return nil, fmt.Errorf("打开启动锁文件: %w", err)
	}
	if err := flockExclusive(f); err != nil {
		_ = f.Close()
		if errors.Is(err, errSingleInstanceHeld) {
			return nil, fmt.Errorf("单实例守卫拒绝启动：%w（锁路径 %s；确认没有第二个实例在运行）", err, path)
		}
		return nil, fmt.Errorf("对启动锁文件 %s 加独占锁: %w", path, err)
	}
	return &instanceLock{file: f, path: path}, nil
}

func (l *instanceLock) Close() error {
	if l == nil || l.file == nil {
		return nil
	}
	return l.file.Close()
}
