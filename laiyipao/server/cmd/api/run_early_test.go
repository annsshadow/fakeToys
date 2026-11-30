// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package main

// run() 的进程副作用在监听之后才发生；启动序列的前两步（配置文件读取、
// 配置语义校验）是真错误路径，不需要数据库也不需要端口。这里用真文件、
// 真环境变量驱动，断言错误被逐层包装成 run() 的返回值。

import (
	"path/filepath"
	"strings"
	"testing"
)

// TestRunConfigFileMissing 覆盖 CONFIG_FILE 非空但文件不存在的分支：
// 必须是 read config 的直接错误，不能继续走到 config.Load / 连库。
func TestRunConfigFileMissing(t *testing.T) {
	t.Setenv("CONFIG_FILE", filepath.Join(t.TempDir(), "no-such-config.yaml"))
	err := run()
	if err == nil {
		t.Fatal("CONFIG_FILE 指向不存在的文件时 run() 应返回错误")
	}
}

// TestRunRejectsInvalidConfig 覆盖 cfg.Validate() 失败分支。
// ACCESS_TTL=0s 会让签发的令牌立刻过期 —— 服务"能起来但行为已错"，
// 必须在连库之前被拦住，并带上"配置校验失败"上下文。
func TestRunRejectsInvalidConfig(t *testing.T) {
	t.Setenv("CONFIG_FILE", "")
	t.Setenv("ACCESS_TTL", "0s")
	err := run()
	if err == nil {
		t.Fatal("ACCESS_TTL=0s 时 run() 应在连库前失败")
	}
	if !strings.Contains(err.Error(), "配置校验失败") {
		t.Errorf("错误应点名是配置校验失败：%v", err)
	}
}
