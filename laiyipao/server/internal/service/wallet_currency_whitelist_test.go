// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// t68：货币白名单的注释与代码必须说的是同一件事。
//
// walletTokens 上方的注释曾声称三种道具「唯一」的发放途径是商城，
// 而代码里兑换码（redeemRewardCurrencyOK）、邮件附件（isWalletKey）、
// 后台 AdminGrantCurrency（grantWallet）都共用同一组白名单。
// 注释已改成以代码为准；这里把代码侧的事实钉住，防止再漂。
import (
	"sort"
	"testing"
)

func t68SortedKeys[V any](m map[string]V) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

func t68SameStrings(a, b []string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

func TestWalletCurrencyWhitelistsStayConsistent(t *testing.T) {
	wantCols := []string{"coin", "energy", "gem", "keys"}
	wantTokens := []string{"gem_wash_token", "mastery_reset", "revive_token"}

	if got := t68SortedKeys(walletColumns); !t68SameStrings(got, wantCols) {
		t.Errorf("walletColumns = %v，期望 %v（新增/删除货币必须同步所有发放路径）", got, wantCols)
	}
	if got := t68SortedKeys(walletTokens); !t68SameStrings(got, wantTokens) {
		t.Errorf("walletTokens = %v，期望 %v（新增/删除货币必须同步所有发放路径）", got, wantTokens)
	}

	// 两组名单必须互斥：同名键会让 grantWallet 先命中列分支、道具永远发不出去。
	for k := range walletTokens {
		if _, ok := walletColumns[k]; ok {
			t.Errorf("%q 同时出现在 walletColumns 与 walletTokens", k)
		}
	}

	// 同一组白名单被四条发放路径共用：任一不一致都会造成
	// 「这里能发、那里 400」的分裂（注释与代码不一致的同族问题）。
	all := append(append([]string{}, wantCols...), wantTokens...)
	sort.Strings(all)
	for _, k := range all {
		if !isWalletKey(k) {
			t.Errorf("邮件附件（isWalletKey）不认 %q", k)
		}
		if !redeemRewardCurrencyOK(k) {
			t.Errorf("兑换码（redeemRewardCurrencyOK）不认 %q", k)
		}
		if !validWalletCurrency(k) {
			t.Errorf("商城 payload（validWalletCurrency）不认 %q", k)
		}
	}

	// equipment_<id> 只在商城 payload 合法：兑换码走 grantWallet，发不了装备。
	if !validWalletCurrency("equipment_1") {
		t.Error("商城 payload 应认 equipment_1（种子能造装备商品，后台必须能改）")
	}
	if redeemRewardCurrencyOK("equipment_1") {
		t.Error("兑换码不应认 equipment_1：grantWallet 发不了装备，建码成功会让玩家兑换时才 400")
	}

	// 拼错的货币名必须一律拒绝，不能因为是「未知道具」就静默成功。
	for _, k := range []string{"cino", "", "revive_tokens"} {
		if validWalletCurrency(k) {
			t.Errorf("validWalletCurrency(%q) = true，拼错的名字必须拒绝", k)
		}
		if redeemRewardCurrencyOK(k) {
			t.Errorf("redeemRewardCurrencyOK(%q) = true，拼错的名字必须拒绝", k)
		}
		if isWalletKey(k) {
			t.Errorf("isWalletKey(%q) = true，拼错的名字必须拒绝", k)
		}
	}
}
