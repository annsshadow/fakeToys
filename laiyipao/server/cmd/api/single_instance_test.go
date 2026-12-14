// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//go:build !windows

package main

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
)

func TestAcquireInstanceLockDisabledByDefault(t *testing.T) {
	t.Setenv(singleInstanceLockEnv, "")
	lock, err := acquireInstanceLock()
	if err != nil {
		t.Fatalf("未设置锁路径应直接放行: %v", err)
	}
	if lock != nil {
		t.Fatal("未设置锁路径不应持有锁")
	}
}

func TestAcquireInstanceLockRejectsRelativePath(t *testing.T) {
	t.Setenv(singleInstanceLockEnv, "relative.lock")
	_, err := acquireInstanceLock()
	if err == nil {
		t.Fatal("相对路径必须被拒绝")
	}
}

func TestAcquireInstanceLockSecondFailsAndReleasesOnClose(t *testing.T) {
	path := filepath.Join(t.TempDir(), "instance.lock")
	t.Setenv(singleInstanceLockEnv, path)

	first, err := acquireInstanceLock()
	if err != nil {
		t.Fatalf("首次加锁应成功: %v", err)
	}
	if first == nil {
		t.Fatal("锁已启用但返回 nil")
	}

	// 同一进程内第二个 fd 再次加 flock（Linux flock 以 fd 为单位）应失败。
	_, err = acquireInstanceLock()
	if !errors.Is(err, errSingleInstanceHeld) {
		t.Fatalf("第二个实例应被拒绝，得到: %v", err)
	}

	if err := first.Close(); err != nil {
		t.Fatalf("释放锁: %v", err)
	}
	// 释放后应能重新加锁（等价于进程退出后 OS 回收）。
	second, err := acquireInstanceLock()
	if err != nil {
		t.Fatalf("释放后重新加锁应成功: %v", err)
	}
	_ = second.Close()
}

func TestAcquireInstanceLockCreatesParentDir(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "nested", "lockdir")
	path := filepath.Join(dir, "instance.lock")
	t.Setenv(singleInstanceLockEnv, path)

	lock, err := acquireInstanceLock()
	if err != nil {
		t.Fatalf("应自动创建父目录并加锁: %v", err)
	}
	defer func() { _ = lock.Close() }()
	info, err := os.Stat(path)
	if err != nil || info.Size() != 0 {
		t.Fatalf("锁文件应存在且为空: err=%v info=%v", err, info)
	}
}
