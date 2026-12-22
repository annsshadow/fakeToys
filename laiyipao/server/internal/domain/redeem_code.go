// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import (
	"errors"
	"fmt"
	"strings"
	"unicode/utf8"
)

// MaxRedeemCodeLen 兑换码长度上限（按字符数）。
//
// 兑换码都是短串（如 "E2E123456"、"R78-DRIFT"）；64 足够容纳任何真实码，
// 同时把超长垃圾挡在 SQL 与日志之外。
const MaxRedeemCodeLen = 64

var (
	// ErrRedeemCodeEmpty 兑换码为空（含纯空白）。
	ErrRedeemCodeEmpty = errors.New("兑换码不能为空")
	// ErrRedeemCodeTooLong 兑换码超过 MaxRedeemCodeLen 个字符。
	ErrRedeemCodeTooLong = errors.New("兑换码过长")
)

// NormalizeRedeemCode 是兑换码的唯一规范化入口：去首尾空白，拒绝空码与超长码。
//
// 兑换与建码两条路径必须共用它：
//   - 兑换在库里是**精确匹配**（`WHERE code = $1`），玩家从输入框/剪贴板
//     带进来的首尾空白会让一个有效码变成「无效」；
//   - 后台建码此前原样落库、也不限长，于是 "  ABC  " 永远匹配不到玩家输入
//     的 "ABC"，65 字符的码则被兑换入口直接拒绝 —— 两种码都永远兑换不到，
//     而运营在列表里看得见它们。
//
// 大小写不动：库里的码区分大小写，擅自 ToUpper 会把小写码改成另一个码。
// 码中间的空白也不动（与兑换侧一致，避免把既有码判成不可兑换）。
func NormalizeRedeemCode(raw string) (string, error) {
	code := strings.TrimSpace(raw)
	if code == "" {
		return "", ErrRedeemCodeEmpty
	}
	if n := utf8.RuneCountInString(code); n > MaxRedeemCodeLen {
		return "", fmt.Errorf("%w（%d 个字符，最多 %d）", ErrRedeemCodeTooLong, n, MaxRedeemCodeLen)
	}
	return code, nil
}
