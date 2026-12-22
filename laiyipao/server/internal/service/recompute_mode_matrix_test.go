// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// t224：按 t221 审计的 R1–R3、R5 补「三档 × 整局重算」的端到端矩阵。
//
// 已有覆盖是零散的：空哈希/enforce 在 recompute_engine_test.go、
// 哈希不符/enforce 在同文件、reactions 不符在三档在 recompute_reactions_test.go。
// 缺的正是「同一输入在各档位的处置差异」本身：
// 档位是灰度与止损的全部机制，只测 enforce 等于只测最严的一档。

import (
	"context"
	"errors"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// ledgerRow 是台账里一行中与处置有关的列。
type ledgerRow struct {
	Mode          string
	Rejected      bool
	Fields        []string
	EngineVersion string
}

// ledgerRowsOf 按 user 取台账行（按 id 升序）。
//
// ⚠️ 必须按 user_id 过滤：openTestService 连的是共享库，
// 别的用例也在同一张表写（recompute_engine_test.go 的注释记着这个坑）。
func (ts *testService) ledgerRowsOf(t *testing.T, ctx context.Context, userID int64) []ledgerRow {
	t.Helper()
	rows, err := ts.pool.Query(ctx,
		`SELECT mode, rejected, mismatched_fields, engine_version
		 FROM settle_recomputes WHERE user_id = $1 ORDER BY id`, userID)
	if err != nil {
		t.Fatalf("读台账失败：%v", err)
	}
	defer rows.Close()
	var out []ledgerRow
	for rows.Next() {
		var r ledgerRow
		if err := rows.Scan(&r.Mode, &r.Rejected, &r.Fields, &r.EngineVersion); err != nil {
			t.Fatalf("扫台账失败：%v", err)
		}
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("遍历台账失败：%v", err)
	}
	return out
}

// TestSettleEmptyHashModes 钉住 R2：空哈希在 shadow/off 两档的处置。
//
// 语义（t126 的 fail-closed 之后）：
//   - enforce：拒绝（已由 recompute_engine_test.go:435 覆盖）
//   - shadow/off：放行、计 skipped、**不写台账**（空哈希不是「算出来的不符」，
//     写进去会污染不符率，还能被刷来稀释真实不符或触发熔断）
func TestSettleEmptyHashModes(t *testing.T) {
	for _, mode := range []string{RecomputeShadow, RecomputeOff} {
		t.Run(mode, func(t *testing.T) {
			ts := openTestService(t)
			ctx := context.Background()
			useRecomputeMode(t, ts, mode)
			uid := ts.newUser(t, ctx)
			ts.grant(t, ctx, uid, map[string]int64{"energy": 200})

			tp, err := ts.StartBattle(ctx, uid, 1)
			if err != nil {
				t.Fatalf("开局失败：%v", err)
			}

			ts.resetEngineCounters()
			in := loseSettleInput() // ReplayHash 为空串
			if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, in); err != nil {
				t.Fatalf("%s 档空哈希不该拒发（只有 enforce fail-closed），实际 %v", mode, err)
			}
			if c := ts.EngineCounters(); c.Skipped != 1 || c.Mismatch != 0 || c.Verified != 0 {
				t.Errorf("空哈希应只计 skipped，实际 %+v", c)
			}
			if n := len(ts.ledgerRowsOf(t, ctx, uid)); n != 0 {
				t.Errorf("空哈希不是不符，不得写台账，实际 %d 行", n)
			}
		})
	}
}

// TestSettleHashMismatchModes 钉住 R1/R3：哈希不符在三个档位的处置矩阵。
//
//   - enforce：拒发（ErrReplaySkillsMismatch），台账 rejected=true
//   - shadow/off：放行，台账 rejected=false 且 mode 就是当前档位
//
// off 档那一条是**行为钉**：off 只是不拒，并不是「不重算不记录」——
// 这正是运营在排查误伤时要看的证据，也是 00043 迁移放宽 mode CHECK 的原因。
func TestSettleHashMismatchModes(t *testing.T) {
	for _, tc := range []struct {
		mode       string
		wantReject bool
	}{
		{RecomputeEnforce, true},
		{RecomputeShadow, false},
		{RecomputeOff, false},
	} {
		t.Run(tc.mode, func(t *testing.T) {
			ts := openTestService(t)
			ctx := context.Background()
			useRecomputeMode(t, ts, tc.mode)
			uid := ts.newUser(t, ctx)
			ts.grant(t, ctx, uid, map[string]int64{"energy": 200})

			in, tp, err := ts.realHashSettle(t, ctx, uid, 1)
			if err != nil {
				t.Fatalf("开局失败：%v", err)
			}
			in.ReplayHash = flipHex(in.ReplayHash)

			ts.resetEngineCounters()
			_, err = ts.SettleBattle(ctx, uid, tp.TokenID, in)
			if tc.wantReject {
				if !errors.Is(err, ErrReplaySkillsMismatch) {
					t.Fatalf("enforce 档哈希不符应拒发，实际 %v", err)
				}
			} else if err != nil {
				t.Fatalf("%s 档哈希不符不该拒发，实际 %v", tc.mode, err)
			}
			if c := ts.EngineCounters(); c.Mismatch != 1 {
				t.Errorf("应计 1 次 mismatch，实际 %+v", c)
			}

			rows := ts.ledgerRowsOf(t, ctx, uid)
			if len(rows) != 1 {
				t.Fatalf("应写恰好 1 行台账，实际 %d 行", len(rows))
			}
			if rows[0].Mode != tc.mode {
				t.Errorf("台账 mode 应为 %q，实际 %q", tc.mode, rows[0].Mode)
			}
			if rows[0].Rejected != tc.wantReject {
				t.Errorf("台账 rejected 应为 %v，实际 %v", tc.wantReject, rows[0].Rejected)
			}
			if rows[0].EngineVersion != RecomputeEngineVersionWholeBattle {
				t.Errorf("engine_version 应为 %q，实际 %q",
					RecomputeEngineVersionWholeBattle, rows[0].EngineVersion)
			}
		})
	}
}

// TestSettleStatsMismatchModes 钉住 R1 的另一半：
// **哈希相符、战绩不符** 时三档的端到端处置。
//
// 这是 t221 标的 WEAK：recompute_stats_compare_test.go 只测了
// replayStatsMismatches 这个纯函数，没有任何一条用例证明
// 「它真的接在 SettleBattle 的拒发/台账路径上」。纯函数单测无法发现
// 「函数写对了但没人调用」。
//
// 这里改 kills（引擎计数器，精确比对），并守住守恒前置校验：
// 若 kills+1+leaked 会超总怪数，改 leaked 不现实，直接跳过并说明。
func TestSettleStatsMismatchModes(t *testing.T) {
	maxKills := domain.MaxKillsFor(domain.GenerateLevel(1))
	for _, tc := range []struct {
		mode       string
		wantReject bool
	}{
		{RecomputeEnforce, true},
		{RecomputeShadow, false},
		{RecomputeOff, false},
	} {
		t.Run(tc.mode, func(t *testing.T) {
			ts := openTestService(t)
			ctx := context.Background()
			useRecomputeMode(t, ts, tc.mode)
			uid := ts.newUser(t, ctx)
			ts.grant(t, ctx, uid, map[string]int64{"energy": 200})

			in, tp, err := ts.realHashSettle(t, ctx, uid, 1)
			if err != nil {
				t.Fatalf("开局失败：%v", err)
			}
			switch {
			case in.Kills+in.Leaked+1 <= maxKills:
				in.Kills++ // 哈希不动：算得出来，但引擎统计对不上
			case in.Kills > 0:
				in.Kills-- // 反向同样是不符（计数器精确比对），且不碰守恒上界
			default:
				t.Skipf("kills=%d leaked=%d，无法在不触发守恒校验的前提下制造统计不符",
					in.Kills, in.Leaked)
			}

			ts.resetEngineCounters()
			_, err = ts.SettleBattle(ctx, uid, tp.TokenID, in)
			if tc.wantReject {
				if !errors.Is(err, ErrReplaySkillsMismatch) {
					t.Fatalf("enforce 档统计不符应拒发，实际 %v", err)
				}
			} else if err != nil {
				t.Fatalf("%s 档统计不符不该拒发，实际 %v", tc.mode, err)
			}
			if c := ts.EngineCounters(); c.Mismatch != 1 {
				t.Errorf("应计 1 次 mismatch，实际 %+v", c)
			}

			rows := ts.ledgerRowsOf(t, ctx, uid)
			if len(rows) != 1 {
				t.Fatalf("应写恰好 1 行台账，实际 %d 行", len(rows))
			}
			if rows[0].Rejected != tc.wantReject {
				t.Errorf("台账 rejected 应为 %v，实际 %v", tc.wantReject, rows[0].Rejected)
			}
			found := false
			for _, f := range rows[0].Fields {
				if f == "kills" {
					found = true
				}
			}
			if !found {
				t.Errorf("mismatched_fields 应含 kills，实际 %v", rows[0].Fields)
			}
		})
	}
}

// TestSettleBreakerDemotionDoesNotReject 钉住 R5：
// **熔断降级之后，结算路径真的不再拒发**。
//
// 熔断判定本身由 recompute_gate_test.go 覆盖；这里要验的是
// 「Decide 判了降级 → SettleBattle 不再拒发 → 台账如实记 shadow」这一段接线。
// 端到端制造 200 条不符既慢又会污染共享库的熔断统计
// （MinBreakerSamples=200），所以注入一个确定性的不符率让闸门降级，
// 再走完整的 SettleBattle。
func TestSettleBreakerDemotionDoesNotReject(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	useRecomputeMode(t, ts, RecomputeEnforce)
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 200})

	in, tp, err := ts.realHashSettle(t, ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	in.ReplayHash = flipHex(in.ReplayHash)

	// 对照：未熔断时同一输入确实会被拒（否则下面的「不拒」证明不了熔断）。
	if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, in); !errors.Is(err, ErrReplaySkillsMismatch) {
		t.Fatalf("对照：enforce 未熔断时应拒发，实际 %v", err)
	}

	g := NewRecomputeGate(RecomputeEnforce, func(context.Context, time.Time) (int, int, error) {
		return 500, 1000, nil // 50% 不符率 → 必熔断
	})
	if d := g.Decide(ctx, time.Now(), ScopeEngine); !d.Demoted {
		t.Fatalf("闸门应熔断降级，实际 %+v", d)
	}
	ts.Service.gate.Store(g)

	// 拒发发生在事务之前，token 未被占用，同一局可以再来一次。
	ts.resetEngineCounters()
	if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, in); err != nil {
		t.Fatalf("熔断降级后不得再拒发，实际 %v", err)
	}

	rows := ts.ledgerRowsOf(t, ctx, uid)
	if len(rows) != 2 {
		t.Fatalf("应有两行台账（拒发一次 + 降级放行一次），实际 %d 行", len(rows))
	}
	if !rows[0].Rejected || rows[0].Mode != RecomputeEnforce {
		t.Errorf("第一行应是 enforce 拒发，实际 %+v", rows[0])
	}
	if rows[1].Rejected {
		t.Error("降级后的台账 rejected 必须为 false")
	}
	if rows[1].Mode != RecomputeShadow {
		t.Errorf("降级后台账 mode 应为 %q，实际 %q", RecomputeShadow, rows[1].Mode)
	}
}
