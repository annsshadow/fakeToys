// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//go:build !windows

package main

import (
	"errors"
	"fmt"
	"os"
	"syscall"
)

// flockExclusive 用 flock 加非阻塞独占锁；锁被占用时返回 errSingleInstanceHeld。
// 锁与文件描述符绑定，进程退出（正常/崩溃）时内核自动释放，不会留下陈旧锁。
func flockExclusive(f *os.File) error {
	if err := syscall.Flock(int(f.Fd()), syscall.LOCK_EX|syscall.LOCK_NB); err != nil {
		if errors.Is(err, syscall.EWOULDBLOCK) || errors.Is(err, syscall.EAGAIN) {
			return fmt.Errorf("%w: %w", errSingleInstanceHeld, err)
		}
		return err
	}
	return nil
}
