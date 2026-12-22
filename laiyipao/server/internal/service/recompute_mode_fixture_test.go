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
	in.DurationMs = 1000
	in.Shots, in.Hits, in.HeatMax = 1, 0, 0
	in.Result = "lose"
}
