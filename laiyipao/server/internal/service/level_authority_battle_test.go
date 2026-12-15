// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// R660（2026-12-15）D1 表权威在开战/结算链上的契约回归。
//
// 背景：D1（bb5e023fa）只让 /levels/:id 与 /config.levels 反映 levels 表，
// 但 StartBattle（game.go:85）与 SettleBattle（game.go:253）仍取纯生成器
// domain.CachedLevel。运营改表后，客户端按 generator 关卡打，服务端按
// generator 关卡重算 → 虽然两端一致却都无视了运营改值；若只把结算侧切到
// 表权威而开战侧不动，则两端不一致 → replay_hash 必然不符 → 诚实玩家
// 被 I-6 拒发。本文件把「开战与结算同源、且同源就是表权威」钉成契约：
//
//   - TestStartBattleUsesTableAuthority：运营改 base_hp 后，开战下发的
//     token.level 必须反映表值（旧码下发 generator 值 → RED）。
//   - TestTableAuthoritySettleHPLeft：改表后玩家按表关卡上报合法 hp_left
//     （>generator 上界 1000、<表上界 987654）必须按表关卡验过（旧码结算用
//     generator 关卡做 hp_left 上界 → 误判超血 RED）。replay_hash 同表关卡算
//     真值，一并保证整条结算链（含 I-6 重算）走通。

import (
	"context"
	"encoding/json"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// computedTableHashFor 按「表权威关卡 + 真种子 + 真构筑 + 选牌」跑引擎，
// 返回玩家本该上报的 replay_hash。与 recompute_engine.go 的组装同源
// （domain.ReplayWithExtraBaseHp），只是不传期望值、取 ComputedHash。
func (ts *testService) computedTableHashFor(
	t *testing.T, ctx context.Context, userID int64, levelID int,
	cardPicks []int, tp BattleTokenResp,
) string {
	t.Helper()

	// 关卡必须从表权威入口取 —— 这是本契约的核心。
	gl, err := ts.PlayerLevel(ctx, levelID)
	if err != nil {
		t.Fatalf("PlayerLevel(%d) 失败：%v", levelID, err)
	}
	build, err := ts.LoadBuildSnapshot(ctx, userID)
	if err != nil {
		t.Fatalf("读构筑快照失败：%v", err)
	}
	buildRaw, err := json.Marshal(build)
	if err != nil {
		t.Fatalf("构筑快照编码失败：%v", err)
	}
	var bs domain.BuildSnapshot
	if err := json.Unmarshal(buildRaw, &bs); err != nil {
		t.Fatalf("构筑快照解码失败：%v", err)
	}

	out := domain.ReplayWithExtraBaseHp(
		gl, bs, tp.Seed, cardPicks, "",
		domain.EnemiesByID(), domain.SkillsByID(), domain.DefaultScoreRules(), 0,
	)
	if out.Err != nil {
		t.Fatalf("按表关卡重算跑不起来：%v", out.Err)
	}
	return out.ComputedHash
}

// TestStartBattleUsesTableAuthority 锁定「开战下发的关卡是表权威」。
//
// 旧码 game.go:85 用 domain.CachedLevel(levelID)，改表后 token.level.base_hp
// 仍是生成器的 1000 → 断言失败（RED）。
func TestStartBattleUsesTableAuthority(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	const wantHP = 987654
	if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{
		"base_hp": wantHP, "name": "R660开战表权威",
	}); err != nil {
		t.Fatalf("AdminUpdateLevel 失败：%v", err)
	}

	userID := ts.newUser(t, ctx)
	ts.grant(t, ctx, userID, map[string]int64{"energy": 10})
	tp, err := ts.StartBattle(ctx, userID, 1)
	if err != nil {
		t.Fatalf("StartBattle 失败：%v", err)
	}
	if tp.Level.BaseHP != int64(wantHP) || tp.Level.Name != "R660开战表权威" {
		t.Errorf("开战下发关卡未反映 levels 表：base_hp=%d name=%q（期望 %d）",
			tp.Level.BaseHP, tp.Level.Name, wantHP)
	}
}

// TestTableAuthoritySettleHPLeft 锁定「改表后结算侧用表权威关卡做 hp_left 上界」。
//
// 决定性判据是 validateHPLeft（battle.go:325-335）：hp_left 必须 ≤ gl.BaseHP。
// 运营把 level 1 的 base_hp 从生成器的 1000 调到 987654 后，玩家按表关卡战斗，
// 合法上报 hp_left=5000（>1000、<987654）。旧码结算侧用 domain.CachedLevel(1)
// 的 base_hp=1000 → validateHPLeft 拒 ErrHPLeftExceedsBase（RED）；
// GREEN 后结算侧用 s.PlayerLevel(1) 的 base_hp=987654 → 5000 合法 → 通过。
// replay_hash 同表关卡算真值一并上报，确保整条结算链（含 I-6 重算）走通。
func TestTableAuthoritySettleHPLeft(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	const wantHP = 987654
	if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{
		"base_hp": wantHP, "name": "R660同源表权威",
	}); err != nil {
		t.Fatalf("AdminUpdateLevel 失败：%v", err)
	}

	userID := ts.newUser(t, ctx)
	ts.grant(t, ctx, userID, map[string]int64{"energy": 10})

	tp, err := ts.StartBattle(ctx, userID, 1)
	if err != nil {
		t.Fatalf("StartBattle 失败：%v", err)
	}
	in := loseSettleInput()
	// 决定性：hp_left 落在生成器上界(1000)之上、表权威上界(987654)之内。
	// 旧码结算侧用生成器关卡会把这个合法上报误判为超血。
	in.HPLeft = 5000
	// replay_hash 同表关卡算真值，保证整条结算链（不因 I-6 重算误拒）。
	in.ReplayHash = ts.computedTableHashFor(t, ctx, userID, 1, in.CardPicks, tp)

	if _, err := ts.SettleBattle(ctx, userID, tp.TokenID, in); err != nil {
		t.Fatalf("改表后合法 hp_left=%d 必须按表关卡验过，却被拒：%v", in.HPLeft, err)
	}
}

// TestGetReplayUsesTableAuthority 锁定「回放展示的关卡与玩家实际打的那一关同源」。
//
// getReplay 此前用 domain.CachedLevel（economy.go:1628）。运营改表后，
// 回放页按生成器关卡渲染与验真，而这一局是玩家按表关卡打出来的 → 两端对不上。
// 改表后打一局再读回放：旧码拿到生成器的 base_hp=1000（RED）。
func TestGetReplayUsesTableAuthority(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	const wantHP = 987654
	if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{
		"base_hp": wantHP, "name": "R661回放表权威",
	}); err != nil {
		t.Fatalf("AdminUpdateLevel 失败：%v", err)
	}

	userID := ts.newUser(t, ctx)
	ts.grant(t, ctx, userID, map[string]int64{"energy": 10})
	tp, err := ts.StartBattle(ctx, userID, 1)
	if err != nil {
		t.Fatalf("StartBattle 失败：%v", err)
	}
	if _, err := ts.SettleBattle(ctx, userID, tp.TokenID, loseSettleInput()); err != nil {
		t.Fatalf("结算失败：%v", err)
	}
	var battleID int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM battle_records WHERE user_id = $1 ORDER BY id DESC LIMIT 1`, userID).Scan(&battleID); err != nil {
		t.Fatalf("读战报失败：%v", err)
	}

	for _, read := range []struct {
		name string
		get  func() (ReplayInfo, error)
	}{
		{"GetReplay", func() (ReplayInfo, error) { return ts.GetReplay(ctx, userID, battleID) }},
		{"AdminGetReplay", func() (ReplayInfo, error) { return ts.AdminGetReplay(ctx, battleID) }},
	} {
		info, err := read.get()
		if err != nil {
			t.Fatalf("%s 失败：%v", read.name, err)
		}
		if info.Level.BaseHP != wantHP || info.Level.Name != "R661回放表权威" {
			t.Errorf("%s 的关卡未反映 levels 表：base_hp=%d name=%q（期望 %d）",
				read.name, info.Level.BaseHP, info.Level.Name, wantHP)
		}
	}
}
