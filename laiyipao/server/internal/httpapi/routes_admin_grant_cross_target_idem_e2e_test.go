// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// routes_admin_grant_cross_target_idem_e2e_test.go —— A 类回归守卫。
//
// admin 发币的幂等指纹必须包含 URL 里的目标 userID。商店购买早已把
// path 商品 id 拼进指纹（routes.go 的 BuyIdem 调用点），发币接口曾漏掉
// 同一维度：同一 admin 用同一个 Idempotency-Key + 相同 body 打两个不同
// uid 时，第二次被当成重放——目标用户没发到币、响应却是前一个用户的
// 钱包、审计也不写。正确行为是显式 409 冲突。

import (
	"context"
	"fmt"
	"strings"
	"testing"

	"github.com/gofiber/fiber/v3"
)

// grantAuditCount 数指定目标的发币审计行（与 idempotency_r86_test.go 同口径）。
func grantAuditCount(t *testing.T, e *e2e, uid int64) int {
	t.Helper()
	var n int
	if err := e.pool.QueryRow(context.Background(),
		`SELECT COUNT(*) FROM admin_audit_logs WHERE action='grant_currency' AND target=$1`,
		fmt.Sprint(uid)).Scan(&n); err != nil {
		t.Fatalf("数审计失败：%v", err)
	}
	return n
}

// TestIdemGrantCrossTargetConflict：同 key 同 body 打两个不同 uid，
// 第一人正常 +100，第二人必须 409；第二人余额与审计都不变，
// 且 409 响应不许携带第一人的钱包。
func TestIdemGrantCrossTargetConflict(t *testing.T) {
	e := newE2E(t)
	_, adminTok := e.newAdmin(t, "idemcross")
	uidA, _ := e.newPlayer(t, "idemcrossA")
	uidB, _ := e.newPlayer(t, "idemcrossB")

	beforeA, beforeB := walletCoin(t, e, uidA), walletCoin(t, e, uidB)
	auditsA, auditsB := grantAuditCount(t, e, uidA), grantAuditCount(t, e, uidB)
	t.Logf("PROBE BEFORE A=%d(uid=%d) B=%d(uid=%d) auditsA=%d auditsB=%d",
		beforeA, uidA, beforeB, uidB, auditsA, auditsB)

	key := r86Key(t)
	pathA := fmt.Sprintf("/api/v1/admin/users/%d/grant", uidA)
	pathB := fmt.Sprintf("/api/v1/admin/users/%d/grant", uidB)
	reqBody := map[string]any{"currency": "coin", "amount": 100}

	r1 := postIdem(t, e, pathA, adminTok, key, reqBody)
	if r1.status != fiber.StatusOK {
		t.Fatalf("第一次发币应 200，实际 %d body=%s", r1.status, r1.body)
	}
	if r1.replay {
		t.Error("第一次发币不该是重放")
	}
	t.Logf("PROBE R1(A) status=%d replay=%t body=%s", r1.status, r1.replay, r1.body)

	r2 := postIdem(t, e, pathB, adminTok, key, reqBody)
	t.Logf("PROBE R2(B) status=%d replay=%t body=%s", r2.status, r2.replay, r2.body)
	if r2.status != fiber.StatusConflict {
		t.Fatalf("同 key 打不同目标应显式 409 冲突，实际 %d body=%s", r2.status, r2.body)
	}
	if !strings.Contains(string(r2.body), "idempotency_conflict") {
		t.Errorf("409 响应码应为 idempotency_conflict：%s", r2.body)
	}
	if strings.Contains(string(r2.body), "wallet") {
		t.Errorf("409 响应不该携带任何钱包（更不该是别人的）：%s", r2.body)
	}

	gotA, gotB := walletCoin(t, e, uidA)-beforeA, walletCoin(t, e, uidB)-beforeB
	newAuditsA := grantAuditCount(t, e, uidA) - auditsA
	newAuditsB := grantAuditCount(t, e, uidB) - auditsB
	t.Logf("PROBE AFTER A delta=%+d B delta=%+d (expect A=+100 B=+0)", gotA, gotB)
	t.Logf("PROBE AUDITS A=%d B=%d (expect A=1 B=0)", newAuditsA, newAuditsB)
	if gotA != 100 {
		t.Errorf("第一人余额应 +100，实际 %+d", gotA)
	}
	if gotB != 0 {
		t.Errorf("冲突目标余额应不变（+0），实际 %+d", gotB)
	}
	if newAuditsA != 1 {
		t.Errorf("第一人审计应 +1，实际 %d", newAuditsA)
	}
	if newAuditsB != 0 {
		t.Errorf("冲突目标不该串写审计，实际 +%d", newAuditsB)
	}
}
