// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//go:build windows

package main

import (
	"errors"
	"os"
)

// errSingleInstanceUnsupported：Windows 不是本服务的部署目标（部署文档只给
// Linux systemd），且 flock 语义在该平台不可用。宁可 fail loud，也不静默
// 让「开了守卫却没上锁」的假安全感通过启动。
var errSingleInstanceUnsupported = errors.New("单实例文件锁仅支持 Linux/macOS（本服务部署目标为 Linux）")

func flockExclusive(_ *os.File) error { return errSingleInstanceUnsupported }
