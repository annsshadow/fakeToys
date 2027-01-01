// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

// R666 / #559：读邮件时的周期补足仍然必须两封周期邮件各一封、重复读不产生重复数据；
// user_daily_state 已退役（无读者），断言不再写入。
func TestListMailsEnsuresPeriodicMailOnce(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	var first []MailItem
	for i := 0; i < 2; i++ {
		items, err := ts.ListMails(ctx, uid, 50)
		if err != nil {
			t.Fatalf("第 %d 次读邮件失败：%v", i+1, err)
		}
		if len(items) != len(periodicMailTemplates) {
			t.Fatalf("第 %d 次读邮件应只有 %d 封周期邮件，实际 %d 封",
				i+1, len(periodicMailTemplates), len(items))
		}
		first = items
	}

	// 领取后列表必须反映 claimed=true（此前 SELECT 从 mailboxes 取 claimed，
	// 该列其实在 mail_items 上，真实库会直接 42703 报错）。
	claimedID := first[0].ID
	if _, err := ts.ClaimMail(ctx, ClaimMailInput{UserID: uid, MailboxID: claimedID}); err != nil {
		t.Fatalf("领取邮件失败：%v", err)
	}
	after, err := ts.ListMails(ctx, uid, 50)
	if err != nil {
		t.Fatalf("领取后读邮件失败：%v", err)
	}
	for _, m := range after {
		if want := m.ID == claimedID; m.Claimed != want {
			t.Fatalf("邮件 %d claimed=%v，期望 %v", m.ID, m.Claimed, want)
		}
	}

	var mails, states int
	if err := ts.db.Pool.QueryRow(ctx,
		`SELECT count(*) FROM mailboxes WHERE user_id = $1`, uid).Scan(&mails); err != nil {
		t.Fatalf("查邮件数失败：%v", err)
	}
	if mails != len(periodicMailTemplates) {
		t.Fatalf("周期邮件应幂等为 %d 封，实际 %d 封", len(periodicMailTemplates), mails)
	}
	if err := ts.db.Pool.QueryRow(ctx,
		`SELECT count(*) FROM user_daily_state WHERE user_id = $1`, uid).Scan(&states); err != nil {
		t.Fatalf("查日状态失败：%v", err)
	}
	if states != 0 {
		t.Fatalf("user_daily_state 已退役，不应再写入，实际 %d 行", states)
	}
}
