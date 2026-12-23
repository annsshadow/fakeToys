// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"os"
	"strings"
	"testing"
)

// t269 F3：重算路径的分数规则必须与 /config 同源。
//
// 曾经 replay.go:417 的注释声称 rules「从 /config 转来」，而
// recompute_engine.go 实际写死 domain.DefaultScoreRules()：今天两者恰好相同，
// 一旦 rules 可配置（或 /config 的取值方式变化）就会误拒合法局。
// 注释与代码漂移过一次，所以用源码守卫钉住这一行。
func TestRecomputeUsesConfigScoreRules(t *testing.T) {
	src, err := os.ReadFile("recompute_engine.go")
	if err != nil {
		t.Fatalf("读 recompute_engine.go：%v", err)
	}
	if strings.Contains(string(src), "domain.DefaultScoreRules()") {
		t.Fatalf("recompute_engine.go 又写死了 DefaultScoreRules：" +
			"重算与 /config 必须是同一份（s.gameConfig(ctx).ScoreRules）")
	}
	if !strings.Contains(string(src), "s.gameConfig(ctx).ScoreRules") {
		t.Fatalf("recompute_engine.go 未从 s.gameConfig(ctx).ScoreRules 取规则")
	}
}
