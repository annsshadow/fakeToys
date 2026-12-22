// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"fmt"
	"testing"
)

// mastery_reset 道具消费端点（2026-10 轮）的行为守卫。
//
// `AllocateMastery` 是**只插不删**：点错方向没有途径改向。
// `ResetMastery` 是唯一的「重铸」入口 —— 花 1 件 mastery_reset 清空
// 全部已点亮节点。本文件钉住它的三条关键性质：
//
//  1. **道具不足时 400，节点不动**（`spendToken` 的条件 UPDATE 拦下）；
//  2. **成功后节点真的清空、道具真的扣掉、流水真的写**（不是只写回执）；
//  3. **扣掉就没了** —— 第二次 reset 必然「不足」，证明道具被真实消耗
//     而不是无限重铸。
//
// 全部走真实 DB（scratch 库迁移 + 种子），DB 不可达时整体 Skip。

func TestMasteryResetInsufficientToken(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	// 直接塞 3 个节点（绕开 4 选 2 约束，只测「清空」这一步）。
	nodeIDs := ts.takeMasteryNodeIDs(t, ctx, uid, 3)
	for _, id := range nodeIDs {
		ts.exec(t, `INSERT INTO user_mastery_nodes (user_id, node_id) VALUES ($1,$2)`, uid, id)
	}

	// 新号没有 mastery_reset 道具 → 必须报 ErrBadInput，且节点**不动**。
	if _, err := ts.ResetMastery(ctx, uid); !errors.Is(err, ErrBadInput) {
		t.Fatalf("无道具 reset 应 ErrBadInput（道具不足），实际 %v", err)
	}
	if got := ts.scalar(t, ctx, `SELECT COUNT(*) FROM user_mastery_nodes WHERE user_id=$1`, uid); got != len(nodeIDs) {
		t.Errorf("道具不足时节点不应被清，实存 %d 期望 %d", got, len(nodeIDs))
	}
}

func TestMasteryResetConsumesAndClears(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	nodeIDs := ts.takeMasteryNodeIDs(t, ctx, uid, 3)
	for _, id := range nodeIDs {
		ts.exec(t, `INSERT INTO user_mastery_nodes (user_id, node_id) VALUES ($1,$2)`, uid, id)
	}
	// 发 1 件 mastery_reset（走 grantWallet → grantToken 入账路径）。
	ts.grant(t, ctx, uid, map[string]int64{"mastery_reset": 1})
	if bal := ts.tokenBalance(t, ctx, uid, "mastery_reset"); bal != 1 {
		t.Fatalf("预置道具余额应为 1，实际 %d", bal)
	}

	cleared, err := ts.ResetMastery(ctx, uid)
	if err != nil {
		t.Fatalf("有道具时 reset 应成功：%v", err)
	}
	if cleared != len(nodeIDs) {
		t.Errorf("清掉的节点数应为 %d，实际 %d", len(nodeIDs), cleared)
	}
	if got := ts.scalar(t, ctx, `SELECT COUNT(*) FROM user_mastery_nodes WHERE user_id=$1`, uid); got != 0 {
		t.Errorf("reset 后节点应清空，实存 %d", got)
	}
	if bal := ts.tokenBalance(t, ctx, uid, "mastery_reset"); bal != 0 {
		t.Errorf("道具应被扣到 0，实际 %d", bal)
	}
	// 流水必须写（看板按 currency 聚合时「花了 1 件」才可见）。
	if flows := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1 AND currency='mastery_reset' AND delta=-1`,
		uid); flows != 1 {
		t.Errorf("应写 1 条 mastery_reset 消费流水，实际 %d", flows)
	}
}

func TestMasteryResetIsNotRepeatableFree(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	nodeIDs := ts.takeMasteryNodeIDs(t, ctx, uid, 2)
	for _, id := range nodeIDs {
		ts.exec(t, `INSERT INTO user_mastery_nodes (user_id, node_id) VALUES ($1,$2)`, uid, id)
	}
	ts.grant(t, ctx, uid, map[string]int64{"mastery_reset": 1})

	if _, err := ts.ResetMastery(ctx, uid); err != nil {
		t.Fatalf("第一次 reset 应成功：%v", err)
	}
	// 道具已被扣掉 → 第二次必须「不足」。若这里能成功，等于免费无限重铸。
	if _, err := ts.ResetMastery(ctx, uid); !errors.Is(err, ErrBadInput) {
		t.Fatalf("道具已扣光后第二次 reset 应 ErrBadInput，实际 %v", err)
	}
}

// 空操作不得消耗付费道具（t44）。
//
// 现象：已没有点亮节点时调用 reset 仍然成功并扣 1 件 mastery_reset。
// 真实触发路径：玩家买 2 件以上重铸券 → 首轮重铸成功但回执丢失/超时 → 手动重试，
// 或在另一台设备/旧页面（本地 selected 未清空）再点一次 → 第二次清掉 0 个节点，
// 却照扣一件售价 80 宝石的道具，回执还写着「已重铸」。
// 服务端是唯一裁定方（mastery.vue:364 注释）：没有节点可清就必须拒绝且不动余额/流水/审计。
func TestMasteryResetWithNoNodesDoesNotConsumeToken(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	// 新号没有任何已点亮节点，但买了 2 件重铸券。
	ts.grant(t, ctx, uid, map[string]int64{"mastery_reset": 2})

	cleared, err := ts.ResetMastery(ctx, uid)
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("没有已点亮节点时 reset 应拒绝为 ErrBadInput，实际 cleared=%d err=%v", cleared, err)
	}
	if bal := ts.tokenBalance(t, ctx, uid, "mastery_reset"); bal != 2 {
		t.Errorf("空操作不得扣道具：余额应为 2，实际 %d", bal)
	}
	if flows := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1 AND currency='mastery_reset' AND delta=-1`,
		uid); flows != 0 {
		t.Errorf("被拒绝的空操作不得写消费流水，实际 %d 条", flows)
	}
	if audits := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM admin_audit_logs WHERE action='mastery_reset' AND target=$1`,
		fmt.Sprintf("user#%d", uid)); audits != 0 {
		t.Errorf("被拒绝的空操作不得写审计日志，实际 %d 条", audits)
	}
}

// 首轮重铸成功后重试（超时重发/双端旧态）：第二发不得再扣券。
func TestMasteryResetRetryAfterSuccessChargesOnlyOnce(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	nodeIDs := ts.takeMasteryNodeIDs(t, ctx, uid, 3)
	for _, id := range nodeIDs {
		ts.exec(t, `INSERT INTO user_mastery_nodes (user_id, node_id) VALUES ($1,$2)`, uid, id)
	}
	ts.grant(t, ctx, uid, map[string]int64{"mastery_reset": 2})

	cleared, err := ts.ResetMastery(ctx, uid)
	if err != nil || cleared != len(nodeIDs) {
		t.Fatalf("第一次 reset 应成功清掉 %d 个节点：cleared=%d err=%v", len(nodeIDs), cleared, err)
	}
	if _, err := ts.ResetMastery(ctx, uid); !errors.Is(err, ErrBadInput) {
		t.Fatalf("节点已清空后的重试应拒绝为 ErrBadInput，实际 %v", err)
	}
	if bal := ts.tokenBalance(t, ctx, uid, "mastery_reset"); bal != 1 {
		t.Errorf("两次提交只应扣 1 件：余额应为 1，实际 %d", bal)
	}
	if flows := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1 AND currency='mastery_reset' AND delta=-1`,
		uid); flows != 1 {
		t.Errorf("应只写 1 条 mastery_reset 消费流水，实际 %d", flows)
	}
	if got := ts.scalar(t, ctx, `SELECT COUNT(*) FROM user_mastery_nodes WHERE user_id=$1`, uid); got != 0 {
		t.Errorf("reset 后节点应清空，实存 %d", got)
	}
}

// 并发：手上有 2 件券、3 个节点，4 个并发重置只能有 1 次生效。
// 条件 UPDATE 只保证「不透支余额」；若不在扣券前串行化节点清空，
// 第二个请求会把已经清空的状态再扣一件券（无货可清的二次扣费）。
func TestConcurrentMasteryResetWithSpareTokensChargesOnce(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	nodeIDs := ts.takeMasteryNodeIDs(t, ctx, uid, 3)
	for _, id := range nodeIDs {
		ts.exec(t, `INSERT INTO user_mastery_nodes (user_id, node_id) VALUES ($1,$2)`, uid, id)
	}
	ts.grant(t, ctx, uid, map[string]int64{"mastery_reset": 2})

	const workers = 4
	ok, errs, peak := runParallel(workers, func(int) error {
		_, err := ts.ResetMastery(ctx, uid)
		return err
	})
	mustOverlap(t, peak, workers)

	if ok != 1 {
		t.Fatalf("2 件券、4 个并发重置只有首单有货可清，应恰好 1 次成功，实际 %d 次", ok)
	}
	for _, err := range errs {
		if !errors.Is(err, ErrBadInput) {
			t.Fatalf("后续无货可清的重置应 ErrBadInput，实际 %v", err)
		}
	}
	if bal := ts.tokenBalance(t, ctx, uid, "mastery_reset"); bal != 1 {
		t.Errorf("只应扣 1 件券：余额应为 1，实际 %d", bal)
	}
	if flows := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1 AND currency='mastery_reset' AND delta=-1`,
		uid); flows != 1 {
		t.Errorf("应只写 1 条 mastery_reset 消费流水，实际 %d", flows)
	}
	if got := ts.scalar(t, ctx, `SELECT COUNT(*) FROM user_mastery_nodes WHERE user_id=$1`, uid); got != 0 {
		t.Errorf("节点应被清空，实存 %d", got)
	}
}

// takeMasteryNodeIDs 取 n 个真实存在且**未被 uid 点亮**的专精节点 id。
func (ts *testService) takeMasteryNodeIDs(t *testing.T, ctx context.Context, uid int64, n int) []int {
	t.Helper()
	rows, err := ts.pool.Query(ctx,
		`SELECT n.id FROM mastery_nodes n
		    WHERE NOT EXISTS (SELECT 1 FROM user_mastery_nodes m WHERE m.node_id=n.id AND m.user_id=$1)
		    ORDER BY n.id LIMIT $2`, uid, n)
	if err != nil {
		t.Fatalf("取专精节点失败：%v", err)
	}
	defer rows.Close()
	ids := make([]int, 0, n)
	for rows.Next() {
		var id int
		if err := rows.Scan(&id); err != nil {
			t.Fatalf("scan 节点 id：%v", err)
		}
		ids = append(ids, id)
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("迭代节点：%v", err)
	}
	if len(ids) < n {
		t.Fatalf("专精节点不足 %d 个（内容表缺失？）", n)
	}
	return ids
}

// tokenBalance 读一件道具当前余额（没有行 = 0）。
func (ts *testService) tokenBalance(t *testing.T, ctx context.Context, uid int64, token string) int {
	t.Helper()
	var bal int
	err := ts.pool.QueryRow(ctx,
		`SELECT COALESCE(SUM(balance),0) FROM user_tokens WHERE user_id=$1 AND token=$2`,
		uid, token).Scan(&bal)
	if err != nil {
		t.Fatalf("读道具余额：%v", err)
	}
	return bal
}
