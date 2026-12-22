// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// 常驻归属守卫（t117）。
//
// t110 的只读审计结论是「无可闭环缺口」，但当时的反证是 t111 手工做的
// 两次注入：临时删掉 owner 谓词 → 用例变红 → 还原。手工证据会过期：
// 谓词哪天被删，没有任何测试会红。这里把那两次注入固化成常驻断言，
// 并补一条 optionalUser 组的越权反证。
//
// 与 security_gate_test.go 的区别：那边把 5xx 记成 [UNVERIFIED]（注入后
// 可能就是这样），本文件断言**精确状态码与副作用**，注入时是干净的 FAIL。
//
// 每个用例都有正向对照（资源主人自己能读/能领），否则「一律 404」
// 这种错误实现也能让断言通过。

import (
	"context"
	"fmt"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"
)

// guardWalletCoin 读钱包余额；没有钱包行时按 0 计。
func guardWalletCoin(t *testing.T, e *e2e, uid int64) int {
	t.Helper()
	return e.scalarInt(t, `SELECT COALESCE((SELECT coin FROM user_wallets WHERE user_id=$1),0)`, uid)
}

// guardMailbox 给 uid 建一封未领取的一次性邮件（奖励 1 金币）。
func guardMailbox(t *testing.T, e *e2e, uid int64) int64 {
	t.Helper()
	var id int64
	err := e.pool.QueryRow(context.Background(),
		`INSERT INTO mailboxes (user_id, code, title, body, period, reward_json)
		 VALUES ($1,$2,'守卫邮件','正文','onetime','{"coin":1}'::jsonb) RETURNING id`,
		uid, fmt.Sprintf("guard_mail_%d", time.Now().UnixNano())).Scan(&id)
	if err != nil {
		t.Fatalf("建邮件失败：%v", err)
	}
	return id
}

// guardBattle 给 uid 建一条战报；verify/detail/replay 三条读路径只需要这一行。
func guardBattle(t *testing.T, e *e2e, uid int64, hash string) int64 {
	t.Helper()
	var id int64
	err := e.pool.QueryRow(context.Background(),
		`INSERT INTO battle_records (user_id, level_id, result, stars, replay_hash, build_snapshot)
		 VALUES ($1,1,'win',3,$2,'{}'::jsonb) RETURNING id`, uid, hash).Scan(&id)
	if err != nil {
		t.Fatalf("建战报失败：%v", err)
	}
	return id
}

func guardErrCode(body map[string]any) string {
	errObj, _ := body["error"].(map[string]any)
	code, _ := errObj["code"].(string)
	return code
}

func guardEmptyReasonCode(body map[string]any) string {
	r, _ := body["empty_reason"].(map[string]any)
	code, _ := r["code"].(string)
	return code
}

// TestAuthzOwnerGuardMailClaim：A 不能领取 B 的邮件。
//
// 注入（本地验证后还原）：删掉 service/mail.go ClaimMail 的 `AND m.user_id=$2`。
func TestAuthzOwnerGuardMailClaim(t *testing.T) {
	e := newE2E(t)
	victimID, victimTok := e.newPlayer(t, "guard_mail_v")
	attackerID, attackerTok := e.newPlayer(t, "guard_mail_a")
	mailboxID := guardMailbox(t, e, victimID)

	attackerCoins := guardWalletCoin(t, e, attackerID)
	victimCoins := guardWalletCoin(t, e, victimID)

	status, body := e.post(t, fmt.Sprintf("/api/v1/mail/%d/claim", mailboxID), attackerTok, nil)
	if status != fiber.StatusBadRequest {
		t.Fatalf("越权领取必须被干净拒绝：want 400，got %d body=%v", status, body)
	}
	if code := guardErrCode(body); code != "bad_input" {
		t.Fatalf("越权领取的错误码必须与「邮件不存在」一致（不给预言机）：want bad_input，got %q", code)
	}
	if got := guardWalletCoin(t, e, attackerID); got != attackerCoins {
		t.Fatalf("越权领取不得入账：attacker coin %d → %d", attackerCoins, got)
	}
	if n := e.scalarInt(t, `SELECT count(*) FROM mail_items WHERE mailbox_id=$1`, mailboxID); n != 0 {
		t.Fatalf("越权领取不得写领取状态：mail_items=%d", n)
	}

	// 正向对照：受害者本人仍能领取，证明上面不是「谁都领不了」。
	status, body = e.post(t, fmt.Sprintf("/api/v1/mail/%d/claim", mailboxID), victimTok, nil)
	if status != fiber.StatusOK {
		t.Fatalf("受害者本人领取应成功：got %d body=%v", status, body)
	}
	if got := guardWalletCoin(t, e, victimID); got != victimCoins+1 {
		t.Fatalf("受害者领取后余额应变 +1：%d → %d", victimCoins, got)
	}
}

// TestAuthzOwnerGuardBattleReads：A 不能验真/读 B 的战报。
//
// 注入：删掉 verification.go compareAndRecord 的 `AND br.user_id = $2`，
// 以及 economy.go MyBattleDetail / getReplay 各自的 owner 谓词。
func TestAuthzOwnerGuardBattleReads(t *testing.T) {
	e := newE2E(t)
	victimID, victimTok := e.newPlayer(t, "guard_battle_v")
	_, attackerTok := e.newPlayer(t, "guard_battle_a")
	const hash = "guard-expected-hash"
	battleID := guardBattle(t, e, victimID, hash)
	verifyURL := "/api/v1/battle/verify"
	detailURL := fmt.Sprintf("/api/v1/me/battles/%d", battleID)
	replayURL := fmt.Sprintf("/api/v1/battle/%d/replay", battleID)

	// 1) 越权验真：必须与「不存在」同一 404，且不落验真行。
	status, body := e.post(t, verifyURL, attackerTok, map[string]any{"battle_id": battleID, "replay_hash": "attacker-probe"})
	if status != fiber.StatusNotFound {
		t.Fatalf("越权验真必须 404：got %d body=%v", status, body)
	}
	if n := e.scalarInt(t, `SELECT count(*) FROM replay_verifications WHERE battle_id=$1`, battleID); n != 0 {
		t.Fatalf("越权验真不得落库：rows=%d", n)
	}
	// 2) 越权读详情 / 回放：同样 404。
	if status, body := e.get(t, detailURL, attackerTok); status != fiber.StatusNotFound {
		t.Fatalf("越权读战报详情必须 404：got %d body=%v", status, body)
	}
	if status, body := e.get(t, replayURL, attackerTok); status != fiber.StatusNotFound {
		t.Fatalf("越权读回放必须 404：got %d body=%v", status, body)
	}

	// 正向对照：本人三条路径都通，且拿到的正是自己的战报。
	status, body = e.post(t, verifyURL, victimTok, map[string]any{"battle_id": battleID, "replay_hash": hash})
	if status != fiber.StatusOK {
		t.Fatalf("本人验真应成功：got %d body=%v", status, body)
	}
	if got := num(body, "battle_id"); got != battleID {
		t.Fatalf("本人验真返回的战报 id 不对：want %d，got %d", battleID, got)
	}
	if matched, _ := body["matched"].(bool); !matched {
		t.Fatalf("本人提交同一 hash 应 matched=true：body=%v", body)
	}
	if status, _ := e.get(t, detailURL, victimTok); status != fiber.StatusOK {
		t.Fatalf("本人读战报详情应 200：got %d", status)
	}
	if status, _ := e.get(t, replayURL, victimTok); status != fiber.StatusOK {
		t.Fatalf("本人读回放应 200：got %d", status)
	}
}

// TestAuthzOwnerGuardOptionalUser：optionalUser 端点只认 Authorization，
// `?user_id=` 永远不参与身份判定。
//
// 注入：让 middleware.go 的 userIDFrom 退回读 `?user_id=`。
func TestAuthzOwnerGuardOptionalUserQueryIsNotIdentity(t *testing.T) {
	e := newE2E(t)
	victimID, victimTok := e.newPlayer(t, "guard_opt_v")
	_, attackerTok := e.newPlayer(t, "guard_opt_a")
	// 受害者有 3 场战报：只要身份取自受害者，就不会是 NO_HISTORY。
	for i := 0; i < 3; i++ {
		guardBattle(t, e, victimID, fmt.Sprintf("guard-advice-%d", i))
	}
	adviceURL := func(uid int64) string {
		return fmt.Sprintf("/api/v1/me/advice/action?element=fire&user_id=%d", uid)
	}

	// 攻击者带 ?user_id=受害者：必须仍按自己的空历史回答。
	status, body := e.get(t, adviceURL(victimID), attackerTok)
	if status != fiber.StatusOK {
		t.Fatalf("optionalUser 读取应 200：got %d body=%v", status, body)
	}
	if code := guardEmptyReasonCode(body); code != "NO_HISTORY" {
		t.Fatalf("?user_id= 不得改变身份：want NO_HISTORY，got %q body=%v", code, body)
	}
	// 未登录带 ?user_id=受害者：必须仍是未登录空态。
	status, body = e.get(t, adviceURL(victimID), "")
	if status != fiber.StatusOK {
		t.Fatalf("匿名 optionalUser 读取应 200：got %d body=%v", status, body)
	}
	if code := guardEmptyReasonCode(body); code != "NOT_AUTHENTICATED" {
		t.Fatalf("匿名 + ?user_id= 不得被当成登录：want NOT_AUTHENTICATED，got %q body=%v", code, body)
	}

	// 正向对照：受害者本人请求时能走到「有历史」的分支。
	status, body = e.get(t, adviceURL(victimID), victimTok)
	if status != fiber.StatusOK {
		t.Fatalf("受害者本人读取应 200：got %d body=%v", status, body)
	}
	if code := guardEmptyReasonCode(body); code == "NO_HISTORY" || code == "NOT_AUTHENTICATED" {
		t.Fatalf("受害者有 3 场战报，不应再是空历史/未登录：code=%q body=%v", code, body)
	}
}
