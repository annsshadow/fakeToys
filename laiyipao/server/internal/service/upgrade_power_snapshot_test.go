// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// t538 性能 round3 #5 的纯逻辑证伪：升级后战力在「升级前快照 + 覆盖一个 level」
// 上算出，必须与「重查一次构筑」的 computePower 结果一致，且不污染快照。
// 这些断言不需要数据库，覆盖契约里最容易被改坏的语义。

func TestComputePowerAfterSkillUpgrade(t *testing.T) {
	build := map[string]any{
		"skills": map[string]any{
			"1": map[string]any{"id": 1, "level": 1, "name": " Lance"},
			"2": map[string]any{"id": 2, "level": 5},
		},
		"mastery_nodes": []int{1, 2, 3},
		"equipment":     []int{7, 8},
	}
	before := computePower(build)
	after := ComputePowerAfterSkillUpgrade(build, 1, 2)

	// 升 1 级的战力差应恰为 domain.ComputePower 的 level 系数（120）。
	wantDelta := int64(1) * 120
	if got := after - before; got != wantDelta {
		t.Errorf("升级战力增量 = %d，期望 %d（before=%d after=%d）", got, wantDelta, before, after)
	}

	// 与「重查一次构筑」的口径逐字一致：等价快照手改 level 后 computePower。
	equivalent := map[string]any{
		"skills": map[string]any{
			"1": map[string]any{"id": 1, "level": 2, "name": " Lance"},
			"2": map[string]any{"id": 2, "level": 5},
		},
		"mastery_nodes": []int{1, 2, 3},
		"equipment":     []int{7, 8},
	}
	if want := computePower(equivalent); after != want {
		t.Errorf("升级后战力 = %d，与重查口径 %d 不一致", after, want)
	}

	// 入参快照不得被污染：beforeBuild 还要用来算 power_before 与其它字段。
	if lv := build["skills"].(map[string]any)["1"].(map[string]any)["level"]; lv != 1 {
		t.Errorf("入参 build 的 skills[1].level 被污染：%v，期望 1", lv)
	}
	if got := computePower(build); got != before {
		t.Errorf("入参 build 被污染导致战力变化：%d，期望 %d", got, before)
	}
}

func TestComputePowerAfterSkillUpgradeOtherInputsPreserved(t *testing.T) {
	// 专精节点数与其它技能等级是战力输入的一部分，覆盖一个 level 时保留。
	build := map[string]any{
		"skills":        map[string]any{"2": map[string]any{"level": 5}},
		"mastery_nodes": []int{1, 2, 3},
	}
	after := ComputePowerAfterSkillUpgrade(build, 2, 6)
	want := int64(6*120) + int64(3*80) // 目标技能 6 级 + 3 个专精节点
	if after != want {
		t.Errorf("升级后战力 = %d，期望 %d（其它技能/专精应保留）", after, want)
	}
}

func TestComputePowerAfterSkillUpgradeNilAndMissingSkill(t *testing.T) {
	// 空快照：computePower 返回 0，不应 panic。
	if got := ComputePowerAfterSkillUpgrade(map[string]any{}, 1, 2); got != 0 {
		t.Errorf("空快照战力应为 0，实际 %d", got)
	}

	// 升级的技能不在快照里（异常路径）：仍按新 level 计入，至少反映真实战力，
	// 而不是静默返回旧值 —— 保证 power_after > power_before 的响应契约。
	// 快照里原有的技能 1（level 1 = 120）必须保留，新技能 9（level 3 = 360）叠加。
	build := map[string]any{"skills": map[string]any{"1": map[string]any{"level": 1}}}
	after := ComputePowerAfterSkillUpgrade(build, 9, 3)
	want := int64(1*120 + 3*120)
	if after != want {
		t.Errorf("缺技能时战力 = %d，期望 %d", after, want)
	}
	if _, polluted := build["skills"].(map[string]any)["9"]; polluted {
		t.Error("入参 build 不应被加入新技能条目")
	}
}

func TestComputePowerAfterSkillUpgradeMatchesDomainFormula(t *testing.T) {
	// 钉住公式常量：level 系数 120（domain.ComputePower），防止规则漂移后
	// 纯函数仍写死旧系数而测试不复现。
	in := domain.PowerInput{SkillLevels: map[int]int64{1: 3}}
	if got, want := domain.ComputePower(in), int64(3*120); got != want {
		t.Fatalf("domain.ComputePower 规则已变：%d != %d", got, want)
	}
	build := map[string]any{"skills": map[string]any{"1": map[string]any{"level": 3}}}
	if got := ComputePowerAfterSkillUpgrade(build, 1, 3); got != domain.ComputePower(in) {
		t.Errorf("同等级快照战力 = %d，与 domain.ComputePower %d 不一致", got, domain.ComputePower(in))
	}
}
