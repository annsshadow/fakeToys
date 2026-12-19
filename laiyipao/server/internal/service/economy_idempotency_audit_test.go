// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// t624：经济操作幂等审计 —— 服务端兜底（与 miniapp t620 互补）。
//
// 仓库里已有八类经济写操作的并发测试（SignIn / Redeem / Buy / ClaimTask /
// Settle / ResetMastery / WashGem / Synthesize）。本文件补上**有守卫但此前
// 没有并发测试钉住**的两个高价值操作：
//
//   - ClaimMail：邮件奖励发放。守卫有两层 —— SELECT 的
//     `FOR UPDATE OF m SKIP LOCKED`（并发下第二个事务跳过被锁的 mailbox 行）
//     + INSERT 的 `ON CONFLICT (mailbox_id,user_id) DO UPDATE ... WHERE
//     mail_items.claimed=false` 与 RowsAffected()!=1。
//   - ClaimOfflineReward：挂机收益发放。守卫是 `SELECT last_claim_at ...
//     FOR UPDATE` 行锁，把同一用户的领取串行化；去掉它，并发请求会都读到
//     旧的 last_claim_at，各自算出同一笔 coin 并重复发放。
//
// 断言口径不是「成功数 == 1」——ClaimOfflineReward 在无收益时返回 {coin:0}
// 而不报错，所有调用都「成功」。真正的判据是**钱包增量恰好等于一次奖励**
// 且 wallet_flows 只记一条。这是能捕获双发的证伪点。

import (
	"context"
	"errors"
	"fmt"
	"sync/atomic"
	"testing"
	"time"
)

// TestConcurrentClaimMailGrantsOnce 同一封邮件并发领取，奖励只发一次。
//
// 作弊手法：20 个并发领取同一封 coin=1000 的邮件。守卫缺失时，多个事务
// 都读到未领取并各自 grantWallet，钱包被多次入账。
//
// 断言：① 恰好 1 个成功；② 其余都是 ErrBadInput（不是 5xx/数据库错误）；
// ③ 钱包增量恰好 1000；④ mail_claim 流水恰好 1 条；⑤ claimed 状态行恰好 1 行。
func TestConcurrentClaimMailGrantsOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	// 造一封 onetime 邮件（不走周期唯一键），奖励 1000 coin。
	var mailID int64
	if err := ts.pool.QueryRow(ctx, `
		INSERT INTO mailboxes (user_id, code, title, body, period, reward_json)
		VALUES ($1,$2,'幂等审计','幂等审计','onetime',$3) RETURNING id`,
		uid, fmt.Sprintf("t624_mail_%d", time.Now().UnixNano()), []byte(`{"coin":1000}`)).Scan(&mailID); err != nil {
		t.Fatalf("造邮件失败：%v", err)
	}
	// period_start 有默认值，无需显式给。

	before := ts.wallet(t, ctx, uid).Coin
	const workers = 20
	ok, errs, peak := runParallel(workers, func(int) error {
		_, err := ts.ClaimMail(ctx, ClaimMailInput{UserID: uid, MailboxID: mailID})
		return err
	})
	mustOverlap(t, peak, workers)

	if ok != 1 {
		t.Fatalf("成功领取 %d 次，期望恰好 1 次（错误样本：%v）", ok, errs[:min(3, len(errs))])
	}
	for _, err := range errs {
		if !errors.Is(err, ErrBadInput) {
			t.Fatalf("重复领取返回非业务错误（应为 ErrBadInput）：%v", err)
		}
	}
	after := ts.wallet(t, ctx, uid).Coin
	if after-before != 1000 {
		t.Errorf("钱包增加 %d，期望 1000（不得双发）", after-before)
	}
	flows := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1 AND reason='mail_claim'`, uid)
	if flows != 1 {
		t.Errorf("mail_claim 流水 %d 条，期望 1", flows)
	}
	claims := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM mail_items WHERE mailbox_id=$1 AND user_id=$2 AND claimed=true`, mailID, uid)
	if claims != 1 {
		t.Errorf("claimed=true 状态行 %d 条，期望 1", claims)
	}
	t.Logf("%d 并发领取同一封邮件：成功 %d，钱包 +%d，流水 %d 条", workers, ok, after-before, flows)
}

// TestConcurrentClaimOfflineRewardGrantsOnce 同一用户并发领取挂机收益，只发一次。
//
// 作弊手法：把 last_claim_at 设为 2 小时前（可领 1200 coin），20 个并发领取。
// 守卫缺失时，多个事务都读到 2 小时前这一旧值，各自算出 1200 并重复发放。
//
// 断言：① 所有调用都不报错（无收益返回 {coin:0}）；② 各次 reward 之和恰好
// 1200；③ 钱包增量恰好 1200；④ offline_reward 流水恰好 1 条。
func TestConcurrentClaimOfflineRewardGrantsOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	// 确保行存在（有的建号路径不建 offline_rewards 行），再设为 2 小时前。
	ts.exec(t, `INSERT INTO offline_rewards (user_id) VALUES ($1) ON CONFLICT (user_id) DO NOTHING`, uid)
	setLastClaimAt(t, ts, uid, time.Now().Add(-2*time.Hour))

	before := ts.wallet(t, ctx, uid).Coin
	const workers = 20
	var total int64
	_, errs, peak := runParallel(workers, func(int) error {
		reward, err := ts.ClaimOfflineReward(ctx, uid)
		if err != nil {
			return err
		}
		atomic.AddInt64(&total, reward["coin"])
		return nil
	})
	mustOverlap(t, peak, workers)

	if len(errs) != 0 {
		t.Fatalf("领取报错：%v", errs[:min(3, len(errs))])
	}
	if total != 1200 {
		t.Errorf("并发领取累计发放 %d，期望恰好 1200（只发一次）", total)
	}
	after := ts.wallet(t, ctx, uid).Coin
	if after-before != 1200 {
		t.Errorf("钱包增加 %d，期望 1200（不得双发）", after-before)
	}
	flows := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1 AND reason='offline_reward'`, uid)
	if flows != 1 {
		t.Errorf("offline_reward 流水 %d 条，期望 1", flows)
	}
	t.Logf("%d 并发领取挂机收益：累计发放 %d，钱包 +%d，流水 %d 条", workers, total, after-before, flows)
}
