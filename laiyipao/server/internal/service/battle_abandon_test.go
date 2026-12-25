// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// TestAbandonBattleRefundsEnergy 钉住 P4-5。
//
// # 背景
//
// `StartBattle` 在**开战时**扣体力，而客户端此前**没有**任何放弃路径。
// 于是玩家中途退出：体力扣了、没有战报、没有奖励 ——
// 「什么都没发生，但资源没了」。
//
// # 四条判据
//
//  1. 放弃后体力**全额退回**；
//  2. 放弃后那枚凭证**不能再结算**（否则就等于「打完一次还能再打一次」）；
//  3. **同一枚凭证不能放弃两次**（否则能退两次体力）；
//  4. 放弃别人的凭证 → 404。
func TestAbandonBattleRefundsEnergy(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

	before, err := ts.LoadWallet(ctx, uid)
	if err != nil {
		t.Fatalf("读钱包失败：%v", err)
	}

	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	gl := domain.GenerateLevel(1)
	mid, err := ts.LoadWallet(ctx, uid)
	if err != nil {
		t.Fatalf("读钱包失败：%v", err)
	}
	if mid.Energy != before.Energy-int64(gl.EnergyCost) {
		t.Fatalf("开战应扣 %d 体力：%d → %d", gl.EnergyCost, before.Energy, mid.Energy)
	}

	// 1) 放弃 → 体力全额退回
	refunded, err := ts.AbandonBattle(ctx, uid, tp.TokenID)
	if err != nil {
		t.Fatalf("放弃失败：%v", err)
	}
	if refunded != int64(gl.EnergyCost) {
		t.Errorf("应退回 %d 体力，实际 %d", gl.EnergyCost, refunded)
	}
	after, err := ts.LoadWallet(ctx, uid)
	if err != nil {
		t.Fatalf("读钱包失败：%v", err)
	}
	if after.Energy != before.Energy {
		t.Errorf("放弃后体力应回到 %d，实际 %d", before.Energy, after.Energy)
	}

	// 2) 那枚凭证不能再结算
	if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, loseSettleInput()); err == nil {
		t.Error("放弃过的凭证不应还能结算")
	}

	// 3) 同一枚凭证不能放弃两次（否则能退两次体力）
	if _, err := ts.AbandonBattle(ctx, uid, tp.TokenID); err == nil {
		t.Error("同一枚凭证不应能放弃两次")
	}
	after2, err := ts.LoadWallet(ctx, uid)
	if err != nil {
		t.Fatalf("读钱包失败：%v", err)
	}
	if after2.Energy != before.Energy {
		t.Errorf("重复放弃把体力退了两遍：%d，应为 %d", after2.Energy, before.Energy)
	}

	// 4) 别人的凭证 → 404
	other := ts.newUser(t, ctx)
	tp2, err := ts.StartBattle(ctx, other, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	if _, err := ts.AbandonBattle(ctx, uid, tp2.TokenID); !errors.Is(err, ErrNotFound) {
		t.Errorf("放弃别人的凭证应 ErrNotFound，实际 %v", err)
	}
}

// TestAbandonBattleRefundsTableEnergyCost 钉住「扣多少退多少」。
//
// 开战侧自 R660 起按 levels 表扣体力（game.go:123 用 PlayerLevel），
// 而放弃侧仍取 domain.CachedLevel（battleabandon.go:71）。运营把
// energy_cost 改离生成器值后，两端就不在同一账本上：
// 调高 → 玩家少退；调低 → 退得比扣的多，体力凭空多出来。
//
// 生成器对第 1 关的 energy_cost 是 5+chapter=6，这里改成 7：
// 旧码开战扣 7、放弃退 6 → 钱包少 1（RED）；新码两端都用表值 → 回到原值。
func TestAbandonBattleRefundsTableEnergyCost(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	const wantCost = 7 // 生成器第 1 关是 6，必须取不同的值才能区分来源
	// 必须还原：本测试与 TestEnergyPacingTableMatchesDatabase 共用整包 scratch 库，
	// 改了 levels.energy_cost 不还原会让后者读到 7 而误判生成器与库不一致
	// （全量串行跑时稳定复现，见 note 054 §7）。t.Cleanup 保证失败路径也还原。
	var origCost int
	if err := ts.pool.QueryRow(ctx, `SELECT energy_cost FROM levels WHERE id=1`).Scan(&origCost); err != nil {
		t.Fatalf("读原始 energy_cost 失败：%v", err)
	}
	t.Cleanup(func() {
		_, _ = ts.pool.Exec(context.Background(), `UPDATE levels SET energy_cost=$1 WHERE id=1`, origCost)
	})
	if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"energy_cost": wantCost}); err != nil {
		t.Fatalf("AdminUpdateLevel 失败：%v", err)
	}

	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})
	before, err := ts.LoadWallet(ctx, uid)
	if err != nil {
		t.Fatalf("读钱包失败：%v", err)
	}

	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	mid, err := ts.LoadWallet(ctx, uid)
	if err != nil {
		t.Fatalf("读钱包失败：%v", err)
	}
	if mid.Energy != before.Energy-wantCost {
		t.Fatalf("开战应按表扣 %d 体力：%d → %d", wantCost, before.Energy, mid.Energy)
	}

	refunded, err := ts.AbandonBattle(ctx, uid, tp.TokenID)
	if err != nil {
		t.Fatalf("放弃失败：%v", err)
	}
	if refunded != wantCost {
		t.Errorf("应按表退回 %d 体力，实际 %d", wantCost, refunded)
	}
	after, err := ts.LoadWallet(ctx, uid)
	if err != nil {
		t.Fatalf("读钱包失败：%v", err)
	}
	if after.Energy != before.Energy {
		t.Errorf("放弃后体力应回到 %d，实际 %d", before.Energy, after.Energy)
	}
}

// TestAbandonRefundsActualEnergySpendNotCurrentPrice 钉住 L-1（t166）：
// 退款真值是 wallet_flows 里开局那笔**实扣**，不是 levels 表的**当前**价。
//
// 区分性：开局后把那笔 battle_start 流水的 delta 再减 3（模拟「扣的时候是
// 旧价、现在表里是新价」）。按现价退的实现会退 gl.EnergyCost；按流水退的实现
// 必须退 gl.EnergyCost+3。两种实现对这个用例的返回值不同，所以它能失败。
func TestAbandonRefundsActualEnergySpendNotCurrentPrice(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	gl := domain.GenerateLevel(1)

	const extra = 3
	ts.exec(t, `UPDATE wallet_flows SET delta = delta - $3
		WHERE user_id = $1 AND currency = 'energy' AND reason = 'battle_start' AND ref_id = $2`,
		uid, tp.TokenID, extra)
	wantRefund := int64(gl.EnergyCost) + extra

	before := ts.wallet(t, ctx, uid)
	refunded, err := ts.AbandonBattle(ctx, uid, tp.TokenID)
	if err != nil {
		t.Fatalf("放弃失败：%v", err)
	}
	if refunded != wantRefund {
		t.Errorf("应按流水退 %d 体力，实际 %d（按现价退是 %d）", wantRefund, refunded, gl.EnergyCost)
	}
	after := ts.wallet(t, ctx, uid)
	if after.Energy != before.Energy+wantRefund {
		t.Errorf("钱包应 %d → %d，实际 %d", before.Energy, before.Energy+wantRefund, after.Energy)
	}
}

// TestAbandonRefundsReviveToken 钉住 L-1（t166）：开战扣掉的复活币，放弃时退回。
//
// 判定依据是 wallet_flows 里 `revive_token / battle_start / ref_id=tokenID`
// 那条流水，与 StartBattle 扣币写的是同一条路径。
func TestAbandonRefundsReviveToken(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100, "revive_token": 1})

	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	if !tp.Revived {
		t.Fatalf("有复活币却没用上（Revived=false）")
	}
	if got := ts.tokenBalance(t, ctx, uid, "revive_token"); got != 0 {
		t.Fatalf("开战后复活币应为 0，实际 %d", got)
	}

	if _, err := ts.AbandonBattle(ctx, uid, tp.TokenID); err != nil {
		t.Fatalf("放弃失败：%v", err)
	}
	if got := ts.tokenBalance(t, ctx, uid, "revive_token"); got != 1 {
		t.Errorf("放弃后复活币应回到 1，实际 %d", got)
	}
}

// TestAbandonFallsBackToLevelPriceWithoutFlow 钉住无流水老数据：
// 没有 battle_start 流水时退 0（不是退 levels 的当前价）。
//
// 区分性（t174 ③）：旧实现把 NULL 回退到 gl.EnergyCost，0 体力关卡与
// 无流水老数据都会凭空多退（运营改过价时尤其明显）；
// 正确实现没有可证明的扣减就退 0。
func TestAbandonFallsBackToLevelPriceWithoutFlow(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	// 模拟老数据：开局没留下任何流水。
	ts.exec(t, `DELETE FROM wallet_flows
		WHERE user_id = $1 AND reason = 'battle_start' AND ref_id = $2`, uid, tp.TokenID)

	before := ts.wallet(t, ctx, uid)
	refunded, err := ts.AbandonBattle(ctx, uid, tp.TokenID)
	if err != nil {
		t.Fatalf("放弃失败：%v", err)
	}
	if refunded != 0 {
		t.Errorf("无流水时不应退体力（旧实现退 %d 现价），实际 %d", domain.GenerateLevel(1).EnergyCost, refunded)
	}
	if after := ts.wallet(t, ctx, uid); after.Energy != before.Energy {
		t.Errorf("无流水放弃后钱包应保持 %d，实际 %d", before.Energy, after.Energy)
	}
}

// TestAbandonExpiredTokenRefundsOnce 钉住 t174 ②：
// 过期凭证可以放弃拿回开战实扣，且**只退一次**。
func TestAbandonExpiredTokenRefundsOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	gl := domain.GenerateLevel(1)
	// 把凭证打到过期。
	ts.exec(t, `UPDATE battle_tokens SET expires_at = now() - interval '1 minute' WHERE id = $1`, tp.TokenID)

	before := ts.wallet(t, ctx, uid)
	// 旧实现在这里直接报「这局已经过期了」，钱就永久没了。
	refunded, err := ts.AbandonBattle(ctx, uid, tp.TokenID)
	if err != nil {
		t.Fatalf("过期凭证应可放弃拿回实扣，实际 %v", err)
	}
	if refunded != int64(gl.EnergyCost) {
		t.Errorf("应按实扣退 %d 体力，实际 %d", gl.EnergyCost, refunded)
	}
	if after := ts.wallet(t, ctx, uid); after.Energy != before.Energy+refunded {
		t.Errorf("钱包应 %d → %d，实际 %d", before.Energy, before.Energy+refunded, after.Energy)
	}

	// 第二次放弃必须被拒，且不再退钱。
	if _, err := ts.AbandonBattle(ctx, uid, tp.TokenID); err == nil {
		t.Error("同一枚凭证不应能放弃两次")
	}
	if final := ts.wallet(t, ctx, uid); final.Energy != before.Energy+refunded {
		t.Errorf("重复放弃把体力又退了一遍：%d，应为 %d", final.Energy, before.Energy+refunded)
	}
}

// TestAbandonPriceChangeAfterStart 钉住 L-1 的区分性场景（t182 补充）：
// 退款只看 wallet_flows 的实扣，与「放弃时刻的 levels 现价」无关。
//
// A) 零体力开局：StartBattle 不写流水（grantWallet 跳过 delta==0），
// 之后运营涨价，放弃**不得**退从未扣过的体力。
// 旧实现（无流水回退 gl.EnergyCost）会退涨价后的值 → RED。
// B) 普通开局后涨价：退款仍等于开局实扣，而不是新价。
func TestAbandonPriceChangeAfterStart(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	var origCost int
	if err := ts.pool.QueryRow(ctx, `SELECT energy_cost FROM levels WHERE id=1`).Scan(&origCost); err != nil {
		t.Fatalf("读原始 energy_cost 失败：%v", err)
	}
	t.Cleanup(func() {
		_, _ = ts.pool.Exec(context.Background(), `UPDATE levels SET energy_cost=$1 WHERE id=1`, origCost)
	})

	t.Run("零体力开局后涨价不退", func(t *testing.T) {
		if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"energy_cost": 0}); err != nil {
			t.Fatalf("改价失败：%v", err)
		}
		uid := ts.newUser(t, ctx)
		ts.grant(t, ctx, uid, map[string]int64{"energy": 100})
		before := ts.wallet(t, ctx, uid)

		tp, err := ts.StartBattle(ctx, uid, 1)
		if err != nil {
			t.Fatalf("开局失败：%v", err)
		}
		// 前提守卫：0 体力开局确实不写流水（否则本用例测不到「从未扣过」）。
		var flows int
		if err := ts.pool.QueryRow(ctx,
			`SELECT COUNT(*) FROM wallet_flows
			 WHERE user_id = $1 AND currency = 'energy' AND reason = 'battle_start' AND ref_id = $2`,
			uid, tp.TokenID).Scan(&flows); err != nil || flows != 0 {
			t.Fatalf("0 体力开局不应写流水（flows=%d, %v）", flows, err)
		}

		// 开局后涨价：旧实现会按这个新价退。
		if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"energy_cost": 9}); err != nil {
			t.Fatalf("改价失败：%v", err)
		}
		refunded, err := ts.AbandonBattle(ctx, uid, tp.TokenID)
		if err != nil {
			t.Fatalf("放弃失败：%v", err)
		}
		if refunded != 0 {
			t.Errorf("从未扣过体力时不得退款（旧实现退现价），实际 %d", refunded)
		}
		if after := ts.wallet(t, ctx, uid); after.Energy != before.Energy {
			t.Errorf("钱包应保持 %d，实际 %d", before.Energy, after.Energy)
		}
	})

	t.Run("普通开局后涨价按实扣退", func(t *testing.T) {
		if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"energy_cost": 6}); err != nil {
			t.Fatalf("改价失败：%v", err)
		}
		uid := ts.newUser(t, ctx)
		ts.grant(t, ctx, uid, map[string]int64{"energy": 100})

		tp, err := ts.StartBattle(ctx, uid, 1)
		if err != nil {
			t.Fatalf("开局失败：%v", err)
		}
		before := ts.wallet(t, ctx, uid)
		if _, err := ts.AdminUpdateLevel(ctx, 1, map[string]any{"energy_cost": 9}); err != nil {
			t.Fatalf("改价失败：%v", err)
		}
		refunded, err := ts.AbandonBattle(ctx, uid, tp.TokenID)
		if err != nil {
			t.Fatalf("放弃失败：%v", err)
		}
		if refunded != 6 {
			t.Errorf("应按开局实扣退 6，实际 %d（按现价会是 9）", refunded)
		}
		if after := ts.wallet(t, ctx, uid); after.Energy != before.Energy+6 {
			t.Errorf("钱包应 %d → %d，实际 %d", before.Energy, before.Energy+6, after.Energy)
		}
	})
}
