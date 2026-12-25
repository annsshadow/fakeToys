// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// TestSettleStatsCompareReactions 钉住 t174 ①：reactions 进入整局重算比对。
//
// reactions 决定 loot 与任务进度；只查上界的话，
// 「上界内多报 reactions」能在 enforce 档拿满奖励。
// 哈希相符时引擎已算出真实 ReactionsCount，必须精确比对：
//
//   - enforce 档：多报/少报一律拒发（ErrReplaySkillsMismatch）+ 写台账；
//   - shadow 档：只写台账不拒发（灰度的意义）。
func TestSettleStatsCompareReactions(t *testing.T) {
	for _, tc := range []struct {
		name       string
		mode       string
		mutateReac func(in *domain.SettleInput)
		wantReject bool
	}{
		{name: "enforce-多报", mode: RecomputeEnforce, mutateReac: func(in *domain.SettleInput) { in.Reactions++ }, wantReject: true},
		{name: "enforce-少报", mode: RecomputeEnforce, mutateReac: func(in *domain.SettleInput) { in.Reactions-- }, wantReject: true},
		{name: "shadow-多报", mode: RecomputeShadow, mutateReac: func(in *domain.SettleInput) { in.Reactions++ }, wantReject: false},
		{name: "shadow-少报", mode: RecomputeShadow, mutateReac: func(in *domain.SettleInput) { in.Reactions-- }, wantReject: false},
		{name: "off-多报", mode: RecomputeOff, mutateReac: func(in *domain.SettleInput) { in.Reactions++ }, wantReject: false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			ts := openTestService(t)
			ctx := context.Background()
			useRecomputeMode(t, ts, tc.mode)
			uid := ts.newUser(t, ctx)
			ts.grant(t, ctx, uid, map[string]int64{"energy": 200})

			in, tp, err := ts.realHashSettle(t, ctx, uid, 1)
			if err != nil {
				t.Fatalf("开局失败：%v", err)
			}
			if in.Reactions == 0 {
				// 夹具保证至少一次反应，否则「少报」没有下限可踩（负数会被前置校验拦掉）。
				t.Skipf("本关重算 reactions=0，少报分支无意义，跳过")
			}
			orig := in.Reactions
			tc.mutateReac(&in)

			_, err = ts.SettleBattle(ctx, uid, tp.TokenID, in)
			if tc.wantReject {
				if !errors.Is(err, ErrReplaySkillsMismatch) {
					t.Fatalf("reactions 被改 %d→%d 应拒发，实际 err=%v", orig, in.Reactions, err)
				}
			} else if err != nil {
				t.Fatalf("%s 档不应拒发（灰度/关闭的意义），实际 err=%v", tc.mode, err)
			}

			// 台账：拒发与未拒发都要有证据行。
			if n := ts.countRecomputesOf(t, ctx, uid); n != 1 {
				t.Errorf("%s 档应写 1 行台账，实际 %d", tc.mode, n)
			}
		})
	}
}
