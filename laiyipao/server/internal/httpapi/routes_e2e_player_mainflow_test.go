// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/service"
)

// TestE2EPlayerMainFlowLedger 把一条玩家主流程串成真实 HTTP + 真实 DB 的闭环：
//
//	游客建号 → 查钱包 → 开战 → 结算 → 奖励到账 → 领日常任务 → 升级技能
//
// 与既有分端点用例不同，这条用例的每一步都断言**响应与库内最终状态一致**，
// 而不是只看 200。分端点用例能保证每个 handler 单独正确，却抓不到
// 「开战扣了体力但结算没发币」「领奖响应说给了 500 但库里没加」这类
// 跨端点的账目断裂 —— 那正是玩家主流程最容易坏、又最难被发现的地方。
//
// 状态隔离：用 e.newPlayer 建独立游客账号（guest_token 唯一），Cleanup 级联删干净。
// 需要已 migrate + seed 的库（同 newE2E），连不上则 Skip。
func TestE2EPlayerMainFlowLedger(t *testing.T) {
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "mainflow")

	// --- 0. 建号初始状态：响应与 DB 对齐 ---
	status, body := e.get(t, "/api/v1/wallet/", tok)
	if status != 200 {
		t.Fatalf("初始 wallet 应 200，实际 %d %v", status, body)
	}
	coin0 := num(body, "coin")
	if coin0 != 2000 {
		t.Fatalf("新号初始 coin 应为 2000（initNewUserTx），实际 %d", coin0)
	}
	if dbCoin := int64(e.scalarInt(t, `SELECT coin FROM user_wallets WHERE user_id=$1`, uid)); dbCoin != coin0 {
		t.Fatalf("建号后响应 coin=%d 与 DB coin=%d 不一致", coin0, dbCoin)
	}
	if got := e.scalarInt(t, `SELECT total_battles FROM user_progress WHERE user_id=$1`, uid); got != 0 {
		t.Fatalf("新号 total_battles 应为 0，实际 %d", got)
	}

	// 关卡 1 的体力消耗（levels 表权威，开战侧按它扣）
	energyCost := e.scalarInt(t, `SELECT energy_cost FROM levels WHERE id=1`)
	if energyCost <= 0 {
		t.Fatalf("关卡 1 的 energy_cost 应 > 0，实际 %d", energyCost)
	}
	energy0 := num(body, "energy")

	// --- 1. 开战：token 落库 + 体力按关卡消耗扣减 ---
	status, body = e.post(t, "/api/v1/battle/token", tok, map[string]any{"level_id": 1})
	if status != 200 {
		t.Fatalf("开战应 200，实际 %d %v", status, body)
	}
	tokenID := num(body, "token_id")
	if tokenID <= 0 {
		t.Fatalf("开战必须下发合法 token_id，实际 %v", body)
	}
	if n := e.scalarInt(t, `SELECT COUNT(*) FROM battle_tokens WHERE id=$1 AND user_id=$2 AND level_id=1`, tokenID, uid); n != 1 {
		t.Fatalf("开战 token 应落库（id=%d user=%d），实际命中 %d 行", tokenID, uid, n)
	}
	energyAfterStart := e.scalarInt(t, `SELECT energy FROM user_wallets WHERE user_id=$1`, uid)
	if want := energy0 - int64(energyCost); int64(energyAfterStart) != want {
		t.Errorf("开战体力应 %d-%d=%d，实际 %d", energy0, energyCost, want, energyAfterStart)
	}
	coinAfterStart := int64(e.scalarInt(t, `SELECT coin FROM user_wallets WHERE user_id=$1`, uid))
	if coinAfterStart != coin0 {
		t.Errorf("开战不应扣金币，coin %d→%d", coin0, coinAfterStart)
	}

	// --- 2. 结算：真哈希过 enforce + 战报落库 + 经验/场次到账 ---
	// 显式上报 kills=10：既让经验增量可精确断言（50+kills），又让账目有非零变化。
	// H-1 精确比对 kills 的用例在 service 包内；这里只验证主流程账目串联，
	// 因此切到 shadow 档，允许本用例覆写 kills 做精确经验断言。
	if err := e.svc.SetRecomputeMode(service.RecomputeShadow); err != nil {
		t.Fatalf("切 shadow 档失败：%v", err)
	}
	settle := e.settleBody(t, tokenID)
	settle["kills"] = 10
	status, body = e.post(t, "/api/v1/battle/settle", tok, settle)
	if status != 200 {
		t.Fatalf("结算应 200，实际 %d %v", status, body)
	}
	battleID := num(body, "battle_id")
	if battleID <= 0 {
		t.Fatalf("结算必须下发合法 battle_id，实际 %v", body)
	}
	if n := e.scalarInt(t,
		`SELECT COUNT(*) FROM battle_records WHERE id=$1 AND user_id=$2 AND level_id=1 AND battle_token_id=$3`,
		battleID, uid, tokenID); n != 1 {
		t.Fatalf("战报应落库（id=%d user=%d token=%d），实际命中 %d 行", battleID, uid, tokenID, n)
	}
	if n := e.scalarInt(t, `SELECT COUNT(*) FROM battle_tokens WHERE id=$1 AND used_at IS NOT NULL`, tokenID); n != 1 {
		t.Error("结算后 token 必须盖 used_at（幂等互斥点）")
	}
	// 经验：applyProgress 的 level_exp += 50 + kills（kills 取本次上报值）
	if exp := e.scalarInt(t, `SELECT level_exp FROM user_progress WHERE user_id=$1`, uid); exp != 50+10 {
		t.Errorf("结算后 level_exp 应 50+10=60，实际 %d", exp)
	}
	if nb := e.scalarInt(t, `SELECT total_battles FROM user_progress WHERE user_id=$1`, uid); nb != 1 {
		t.Errorf("结算后 total_battles 应为 1，实际 %d", nb)
	}

	// --- 3. 奖励到账：响应 loot / wallet 与 DB 增量三方一致 ---
	lootMap, ok := body["loot"].(map[string]any)
	if !ok {
		t.Fatalf("结算响应缺 loot：%v", body)
	}
	lootCoin := num(lootMap, "coin")
	if lootCoin <= 0 {
		t.Fatalf("结算 loot.coin 应 > 0（至少 CoinBase），实际 %d", lootCoin)
	}
	respWallet, ok := body["wallet"].(map[string]any)
	if !ok {
		t.Fatalf("结算响应缺 wallet：%v", body)
	}
	respCoin := num(respWallet, "coin")
	dbCoinAfterSettle := int64(e.scalarInt(t, `SELECT coin FROM user_wallets WHERE user_id=$1`, uid))
	if dbCoinAfterSettle != coinAfterStart+lootCoin {
		t.Errorf("金币到账应 = 开战后 %d + loot %d = %d，实际 %d",
			coinAfterStart, lootCoin, coinAfterStart+lootCoin, dbCoinAfterSettle)
	}
	if respCoin != dbCoinAfterSettle {
		t.Errorf("结算响应 wallet.coin=%d 与 DB coin=%d 不一致", respCoin, dbCoinAfterSettle)
	}
	// 战报里存的 loot 必须与响应一致（玩家回看账目不能对不上）
	var storedLootCoin int64
	if err := e.pool.QueryRow(t.Context(),
		`SELECT COALESCE((loot->>'coin')::bigint, 0) FROM battle_records WHERE id=$1`, battleID).
		Scan(&storedLootCoin); err != nil {
		t.Fatalf("读战报 loot 失败：%v", err)
	}
	if storedLootCoin != lootCoin {
		t.Errorf("战报存档 loot.coin=%d 与响应 loot.coin=%d 不一致", storedLootCoin, lootCoin)
	}

	// --- 4. 领日常任务：响应 reward 与 DB 增量一致 + claimed_at 落库 ---
	// daily_signin（id=4，target=1，reward coin=500）。结算只 bump
	// kills/clears/reactions/max_stage，不会替玩家签到，这里显式铺进度。
	day := taskFixtureDay(time.Now())
	e.exec(t, `INSERT INTO user_tasks (user_id, task_id, task_date, progress)
	            VALUES ($1, 4, $2, 1)
	            ON CONFLICT (user_id, task_id, task_date) DO UPDATE SET progress=1`, uid, day)
	status, body = e.post(t, "/api/v1/tasks/4/claim", tok, nil)
	if status != 200 {
		t.Fatalf("领任务应 200，实际 %d %v", status, body)
	}
	reward, ok := body["reward"].(map[string]any)
	if !ok {
		t.Fatalf("领奖响应缺 reward：%v", body)
	}
	rewardCoin := num(reward, "coin")
	if rewardCoin != 500 {
		t.Errorf("daily_signin 奖励 coin 应为 500，实际 %d", rewardCoin)
	}
	dbCoinAfterClaim := int64(e.scalarInt(t, `SELECT coin FROM user_wallets WHERE user_id=$1`, uid))
	if dbCoinAfterClaim != dbCoinAfterSettle+rewardCoin {
		t.Errorf("领奖 coin 应 = %d + %d = %d，实际 %d",
			dbCoinAfterSettle, rewardCoin, dbCoinAfterSettle+rewardCoin, dbCoinAfterClaim)
	}
	if n := e.scalarInt(t,
		`SELECT COUNT(*) FROM user_tasks WHERE user_id=$1 AND task_id=4 AND task_date=$2 AND claimed_at IS NOT NULL`,
		uid, day); n != 1 {
		t.Errorf("领奖后 user_tasks.claimed_at 应落库，实际命中 %d 行", n)
	}

	// --- 5. 升级技能：等级与金币扣减响应/DB 一致 ---
	cost := domain.DefaultSkillRules().CostFrom(1)
	status, body = e.post(t, "/api/v1/me/skills/1/upgrade", tok, nil)
	if status != 200 {
		t.Fatalf("升级技能应 200，实际 %d %v", status, body)
	}
	if lv := num(body, "level"); lv != 2 {
		t.Errorf("升级后响应 level 应为 2，实际 %d", lv)
	}
	if dbLv := e.scalarInt(t, `SELECT level FROM user_skills WHERE user_id=$1 AND skill_id=1`, uid); dbLv != 2 {
		t.Errorf("升级后 DB level 应为 2，实际 %d", dbLv)
	}
	dbCoinAfterUpgrade := int64(e.scalarInt(t, `SELECT coin FROM user_wallets WHERE user_id=$1`, uid))
	if want := dbCoinAfterClaim - cost; dbCoinAfterUpgrade != want {
		t.Errorf("升级 coin 应 = %d - %d = %d，实际 %d", dbCoinAfterClaim, cost, want, dbCoinAfterUpgrade)
	}
	upgradeWallet, ok := body["wallet"].(map[string]any)
	if !ok {
		t.Fatalf("升级响应缺 wallet：%v", body)
	}
	if respCoin := num(upgradeWallet, "coin"); respCoin != dbCoinAfterUpgrade {
		t.Errorf("升级响应 wallet.coin=%d 与 DB coin=%d 不一致", respCoin, dbCoinAfterUpgrade)
	}

	// 端到端账目守恒：最终 coin = 初始 + 战斗掉落 + 任务奖励 - 升级花费
	want := coin0 + lootCoin + rewardCoin - cost
	if dbCoinAfterUpgrade != want {
		t.Errorf("主流程账目不守恒：期望 %d（初始 %d + 战斗 %d + 任务 %d - 升级 %d），实际 %d",
			want, coin0, lootCoin, rewardCoin, cost, dbCoinAfterUpgrade)
	}
}
