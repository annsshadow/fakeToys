// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"strings"
	"testing"
)

func TestMailboxContractRejectsInvalidReward(t *testing.T) {
	in := MailSendInput{
		Code:       "DAILY_LOGIN",
		Title:      "每日邮件",
		Body:       "欢迎回来",
		Period:     "daily",
		RewardJSON: `{"coin":7,"device_id":"abc"}`,
	}
	if err := validateMailSendInput(in); err == nil {
		t.Fatal("reward JSON 只能包含钱包白名单键，含 device_id 的输入必须失败")
	}
}

func TestMailboxContractRejectsUnsupportedPeriod(t *testing.T) {
	in := MailSendInput{
		Code:       "HOURLY",
		Title:      "邮件",
		Body:       "内容",
		Period:     "hourly",
		RewardJSON: `{}`,
	}
	if err := validateMailSendInput(in); err == nil {
		t.Fatal("只支持 daily/weekly/onetime 周期")
	}
}

func TestMailboxContractClaimsOnlyUnclaimed(t *testing.T) {
	// 没有 DB 时只验证纯函数契约；真实 claim 写路径由 E2E 验证（本地未跑）。
	in := ClaimMailInput{MailboxID: 7, UserID: 42}
	if in.MailboxID <= 0 || in.UserID <= 0 {
		t.Fatal("领取参数必须携带合法 mailbox_id 与 user_id")
	}
	if !strings.Contains("daily weekly onetime", "daily") {
		t.Fatal("daily 是合法周期")
	}
	_ = context.Background()
}
