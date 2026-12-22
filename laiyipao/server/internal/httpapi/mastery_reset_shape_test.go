// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"context"
	"sort"
	"testing"
)

// TestE2EMasteryResetResponseMatchesGet 钉住 P3-7。
//
// # 背景
//
// `GET /mastery` 与 `POST /mastery/reset` 的响应形状此前**不一致**：
// reset 少了 `families`（专精系定义）。
//
// 后果：客户端重铸专精后如果靠这个响应刷新专精树，就必须**再拉一次**
// `/mastery`；而更糟的是「两个端点形状一样」这个假设一旦被默认，
// 下一个字段加在一边就会静默不同步 —— 没有任何测试会发现。
//
// # 判据
//
// 两个端点的响应**键集合必须相同**（reset 多一个 reset_cleared）。
//
// 这条能失败：把 `families` 从 reset 的响应里去掉，它立刻红。
func TestE2EMasteryResetResponseMatchesGet(t *testing.T) {
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "mastery_reset_shape")

	// 先拿一个专精重铸券，否则 reset 会 400（缺道具）
	if _, err := e.pool.Exec(context.Background(),
		`INSERT INTO user_tokens (user_id, token, balance)
		 SELECT $1, 'mastery_reset', 1
		 WHERE NOT EXISTS (SELECT 1 FROM user_tokens
		                   WHERE user_id = $1 AND token = 'mastery_reset')`,
		uid); err != nil {
		t.Fatalf("发放重铸券失败（seed/表结构异常）：%v", err)
	}

	// t44：空节点重铸改为 400 且不扣券（空操作不得消耗付费道具）。
	// 本用例要测的是「清空后的响应形状」，所以先真实点亮一个节点，让重铸有货可清。
	if _, err := e.pool.Exec(context.Background(),
		`INSERT INTO user_mastery_nodes (user_id, node_id)
		 SELECT $1, id FROM mastery_nodes ORDER BY id LIMIT 1
		 ON CONFLICT (user_id, node_id) DO NOTHING`, uid); err != nil {
		t.Fatalf("预置专精节点失败：%v", err)
	}

	status, getBody := e.get(t, "/api/v1/mastery/", tok)
	if status != 200 {
		t.Fatalf("GET /mastery 应 200，实际 %d %v", status, getBody)
	}
	status, resetBody := e.post(t, "/api/v1/mastery/reset", tok, map[string]any{})
	if status != 200 {
		t.Fatalf("POST /mastery/reset 应 200，实际 %d %v", status, resetBody)
	}

	getKeys := sortedKeys(getBody)
	resetKeys := sortedKeys(resetBody)

	// reset 允许多一个 reset_cleared，但**不能少**任何一个键。
	for _, k := range getKeys {
		if !containsStr(resetKeys, k) {
			t.Errorf("POST /mastery/reset 的响应缺 %q（GET /mastery 有）—— "+
				"两个端点形状不一致，客户端要靠猜来决定能不能直接刷新 UI", k)
		}
	}
	// 反向：reset 不该有 GET 没有的键（除了 reset_cleared）
	for _, k := range resetKeys {
		if k == "reset_cleared" {
			continue
		}
		if !containsStr(getKeys, k) {
			t.Errorf("POST /mastery/reset 多出 %q（GET /mastery 没有）", k)
		}
	}
	if _, ok := resetBody["reset_cleared"]; !ok {
		t.Error("POST /mastery/reset 应带 reset_cleared（本次清掉的节点数）")
	}
	if resetBody["families"] == nil {
		t.Error("POST /mastery/reset 必须带 families（P3-7：此前缺这个字段）")
	}
}

// TestE2EMasteryResetEmptyRejectedWithoutCharging 端到端钉住 t44：
// 没有已点亮节点时 POST /mastery/reset 必须是 400 bad_input（可被客户端 toast 直接展示），
// 而不是 200 + reset_cleared=0 静默再扣一件售价 80 宝石的 mastery_reset。
func TestE2EMasteryResetEmptyRejectedWithoutCharging(t *testing.T) {
	e := newE2E(t)
	uid, tok := e.newPlayer(t, "mastery_reset_empty")
	ctx := context.Background()
	if _, err := e.pool.Exec(ctx,
		`INSERT INTO user_tokens (user_id, token, balance) VALUES ($1, 'mastery_reset', 2)`,
		uid); err != nil {
		t.Fatalf("发放重铸券失败：%v", err)
	}

	status, body := e.post(t, "/api/v1/mastery/reset", tok, map[string]any{})
	if status != 400 {
		t.Fatalf("空节点重铸应 400 bad_input，实际 %d %v", status, body)
	}
	errObj, _ := body["error"].(map[string]any)
	if errObj["code"] != "bad_input" {
		t.Errorf("错误码应为 bad_input，实际 %v（body=%v）", errObj["code"], body)
	}
	if msg, _ := errObj["message"].(string); msg == "" {
		t.Errorf("应返回可直接展示的中文原因，实际 %q", msg)
	}
	var balance int
	if err := e.pool.QueryRow(ctx,
		`SELECT COALESCE(SUM(balance),0) FROM user_tokens WHERE user_id=$1 AND token='mastery_reset'`,
		uid).Scan(&balance); err != nil {
		t.Fatalf("读重铸券余额失败：%v", err)
	}
	if balance != 2 {
		t.Errorf("被拒绝的空重铸不得扣券：余额应为 2，实际 %d", balance)
	}
	var flows int
	if err := e.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1 AND currency='mastery_reset' AND delta<0`,
		uid).Scan(&flows); err != nil {
		t.Fatalf("读消费流水失败：%v", err)
	}
	if flows != 0 {
		t.Errorf("被拒绝的空重铸不得写消费流水，实际 %d 条", flows)
	}
}

func sortedKeys(m map[string]any) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

func containsStr(list []string, s string) bool {
	for _, v := range list {
		if v == s {
			return true
		}
	}
	return false
}
