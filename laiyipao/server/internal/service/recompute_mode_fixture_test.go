// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// useRecomputeMode 设置重算档位并**重建闸门**。
//
// ⚠️ 只改 Cfg().SettleRecomputeMode 不会影响已经在跑的闸门：
// 运行期唯一真相是 gate 本身（见 initRecomputeGateWith 的注释），
// 所以「设了 enforce 其实还是原档位」是测试里最常见的假绿。
// 需要某一档的用例必须走这里，让档位与断言同名。
func useRecomputeMode(t *testing.T, ts *testService, mode string) {
	t.Helper()
	ts.Service.Cfg().SettleRecomputeMode = mode
	ts.Service.initRecomputeGate()
}

// fillHonestStats 把重算统计填进上报值，并把分数/时长/射击压到合法下界。
//
// t126：哈希相符时服务端会逐项比对战绩，所以「一份合法的结算上报」
// 必须来自同一局的重算结果。分数/时长/射击刻意报低：比对只查「多报」，
// 少报没有作弊收益（shots 必须 >0：kills>0 而射 0 枪自相矛盾）。
func fillHonestStats(in *domain.SettleInput, st domain.ReplayStats) {
	in.Kills = int(st.Kills)
	in.Leaked = int(st.Leaked)
	in.HPLeft = int(st.HPLeft)
	in.Reactions = int(st.Reactions)
	in.Score = 0
	// t224：时长 30s、发射数按 reactions 抬到合法区间。
	//
	// 原来写死 DurationMs=1000、Shots=1：反应上界 = min(shots*8, ...)，
	// 一局反应超过 8 次的回放就会在 ValidateSettle 被拒（实测 62 > 8），
	// 于是 realHashSettle 的用例随种子随机红。30s 仍在「2x+30s」上限内
	//（duration 只查多报上限），发射数上界也足够大。
	in.DurationMs = 30_000
	in.Shots = int(st.Reactions)/domain.MaxReactionsPerHit + 1
	in.Hits = 0
	in.HeatMax = 0
	if st.Win {
		in.Result = "win"
	} else {
		in.Result = "lose"
	}
}
