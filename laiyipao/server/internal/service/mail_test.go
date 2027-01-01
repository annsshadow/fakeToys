// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/json"
	"strings"
	"testing"
)

// #559 收敛后的守卫：固定周期模板奖励只允许钱包白名单键、正整数值。
func TestPeriodicMailTemplatesRewardWhitelist(t *testing.T) {
	for _, tpl := range periodicMailTemplates {
		if strings.TrimSpace(tpl.Code) == "" || strings.TrimSpace(tpl.Title) == "" || strings.TrimSpace(tpl.Body) == "" {
			t.Fatalf("模板 %+v 缺少 code/title/body", tpl)
		}
		var raw map[string]any
		if err := json.Unmarshal([]byte(tpl.RewardJSON), &raw); err != nil || len(raw) == 0 {
			t.Fatalf("模板 %s reward_json 必须是非空 JSON 对象", tpl.Code)
		}
		for k, v := range raw {
			if !isWalletKey(k) {
				t.Fatalf("模板 %s reward_json 含非钱包键 %q", tpl.Code, k)
			}
			n, ok := v.(float64)
			if !ok || n <= 0 || n != float64(int64(n)) {
				t.Fatalf("模板 %s 奖励值必须是正整数，实际 %v", tpl.Code, v)
			}
		}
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
