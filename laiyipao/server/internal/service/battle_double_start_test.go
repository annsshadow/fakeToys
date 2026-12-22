// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// TestStartBattle_ConcurrentDoubleStartChargesOnce 钉住 t167 F1：
// 两个并发的开局请求只能成功一次、只扣一次体力、只发一枚凭证。
//
// 改前：两个事务都先 INSERT battle_tokens 再各自扣体力，互不排斥 →
// 体力扣两次、场上两枚未使用凭证。
//
// 断言「峰值在飞 >= 2」：串行执行时本用例必然通过，不能当证据
// （见 runParallel 的注释）。
func TestStartBattle_ConcurrentDoubleStartChargesOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})
	before := ts.wallet(t, ctx, uid)

	ok, errs, peak := runParallel(2, func(int) error {
		_, err := ts.StartBattle(ctx, uid, 1)
		return err
	})
	if peak < 2 {
		t.Fatalf("并发窗口丢失（峰值 %d）：本用例在串行下必然通过，已失去意义", peak)
	}
	if ok != 1 {
		t.Fatalf("并发开局应只成功一次，实际成功 %d 次：%v", ok, errs)
	}
	if len(errs) != 1 || !errors.Is(errs[0], ErrBadInput) {
		t.Fatalf("失败方应是 ErrBadInput（已有进行中的战斗），实际 %v", errs)
	}

	after := ts.wallet(t, ctx, uid)
	gl := domain.GenerateLevel(1)
	if got := before.Energy - after.Energy; got != int64(gl.EnergyCost) {
		t.Errorf("并发开局扣了 %d 体力，应为一次 %d", got, gl.EnergyCost)
	}
	var open int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM battle_tokens WHERE user_id = $1 AND used_at IS NULL`, uid).Scan(&open); err != nil {
		t.Fatalf("统计未使用凭证失败：%v", err)
	}
	if open != 1 {
		t.Errorf("并发开局发了 %d 枚未使用凭证，应为 1", open)
	}
}

// TestStartBattleRejectsSecondOpenToken 顺序版：未结算/未放弃的第二场开局必须被拒；
// 放弃后立刻能再开；**已过期**的旧凭证不得阻塞。
func TestStartBattleRejectsSecondOpenToken(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

	first, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("第一场开局失败：%v", err)
	}
	if _, err := ts.StartBattle(ctx, uid, 1); !errors.Is(err, ErrBadInput) {
		t.Fatalf("第二场开局应 ErrBadInput，实际 %v", err)
	}

	// 放弃（标记 used_at）之后可以立刻再开。
	if _, err := ts.AbandonBattle(ctx, uid, first.TokenID); err != nil {
		t.Fatalf("放弃失败：%v", err)
	}
	second, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("放弃后应能再开：%v", err)
	}
	if second.TokenID == first.TokenID {
		t.Fatalf("第二场复用了同一枚凭证 %d", first.TokenID)
	}

	// 过期但未使用的旧凭证不得阻塞（过期凭证本来就不能结算）。
	ts.exec(t, `UPDATE battle_tokens SET expires_at = now() - interval '1 minute' WHERE id = $1`,
		second.TokenID)
	if _, err := ts.StartBattle(ctx, uid, 1); err != nil {
		t.Fatalf("过期凭证不应阻塞新开局：%v", err)
	}
}
