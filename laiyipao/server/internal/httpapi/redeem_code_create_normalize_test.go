// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"context"
	"fmt"
	"strings"
	"testing"
	"time"
)

// 建码侧必须与兑换侧走同一个规范化函数。
//
// 兑换路径（routes.go 的 normalizeRedeemCode）会先去首尾空白再做精确匹配
// `WHERE code = $1`（economy.go 的 Redeem）；建码侧此前原样落库、也不限长。
// 于是运营建出的 "  ABC  " 永远匹配不到玩家输入的 "ABC"，65 字符的码则被
// 兑换入口直接拒绝 —— 两种码都永远兑换不到，而运营在列表里看得见它们。
func TestRedeemCodeNormalizedAtCreateEndToEnd(t *testing.T) {
	e := newE2E(t)
	_, tok := e.newAdmin(t, "redexnorm")
	_, ptok := e.newPlayer(t, "redexnormp")

	create := func(t *testing.T, code string) (int, map[string]any) {
		t.Helper()
		return e.post(t, "/api/v1/admin/redeem-codes", tok, map[string]any{
			"code": code, "reward": map[string]any{"coin": 1}, "max_uses": 1,
		})
	}

	// 1) 首尾空白：落库的必须是规范化后的码，且玩家用它能兑换成功。
	raw := fmt.Sprintf("  F31-%d  ", time.Now().UnixNano()%1_000_000_000)
	want := strings.TrimSpace(raw)
	// 修前落的是 raw、修后落的是 want；纯空白/超长两条在修前会真的建行。
	// 全部登记清理，避免重复跑时撞唯一约束把 400 断言变成假通过。
	over := fmt.Sprintf("%s-%d", strings.Repeat("A", 60), time.Now().UnixNano())
	t.Cleanup(func() {
		_, _ = e.pool.Exec(context.Background(),
			`DELETE FROM redeem_codes WHERE code = ANY($1)`, []string{raw, want, "   ", over})
	})

	st, body := create(t, raw)
	if st != 200 {
		t.Fatalf("带首尾空白的建码应 200，实际 %d：%v", st, body)
	}
	item, _ := body["item"].(map[string]any)
	if got, _ := item["code"].(string); got != want {
		t.Errorf("落库码 = %q，期望规范化后的 %q（兑换侧只会按这个精确匹配）", got, want)
	}
	if st, body := e.post(t, "/api/v1/redeem", ptok, map[string]any{"code": want}); st != 200 {
		t.Errorf("玩家输入规范化后的码应兑换成功，实际 %d：%v", st, body)
	}

	// 2) 超长：兑换入口对 >64 字符一律 400，建码侧必须在源头明确拒绝，
	//    而不是建出一个永远兑换不到的码。
	if st, body := create(t, over); st != 400 {
		t.Errorf("%d 字符的码应 400，实际 %d：%v", len(over), st, body)
	}

	// 3) 纯空白：规范化后为空码，同样必须 400，且不得静默改写成别的码。
	if st, body := create(t, "   "); st != 400 {
		t.Errorf("纯空白码应 400，实际 %d：%v", st, body)
	}
}
