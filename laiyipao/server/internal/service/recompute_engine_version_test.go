// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import "testing"

// TestRecomputeEngineVersionIsV3 把整局重算的引擎版本字面量钉死为 v3。
//
// 为什么需要这条独立守卫（R5 收口，2026-12-19）：
//   - recompute_engine_test.go 的台账用例用
//     `engineVersion != RecomputeEngineVersionWholeBattle` 断言，而台账那行
//     也是用同一个常量写的。两者同源 → 把常量改回 v2 时该用例仍绿，
//     是**同义反复**，无法证伪「版本被悄悄回退」。
//   - 关卡进入 levels 表权威后，整局重算的输入已变（R660 / 82a9a8486），
//     版本必须停在 v3；回退到 v2 会把「表权威关卡的合法结算」误判为引擎漂移。
//
// 这条用例故意用**字面量**而非常量自身做期望值 —— 版本回退时必红，
// 才是真正可证伪的守卫。改版本时须同步改这里的字面量并写明理由。
func TestRecomputeEngineVersionIsV3(t *testing.T) {
	const want = "whole-battle/v3"
	if got := RecomputeEngineVersionWholeBattle; got != want {
		t.Fatalf("RecomputeEngineVersionWholeBattle = %q，期望字面量 %q："+
			"R5/R660 后关卡走 levels 表权威，整局重算输入已变，版本不得回退到 v2", got, want)
	}
}
