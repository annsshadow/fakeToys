// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"fmt"
	"strings"
	"unicode/utf8"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

// MaxRedeemCodeLen 兑换码长度上限（按字符数）。
//
// 兑换码都是短串（如 "E2E123456"、"R78-DRIFT"）；64 足够容纳任何真实码，
// 同时把超长垃圾挡在 SQL 与日志之外。
const MaxRedeemCodeLen = 64

// normalizeRedeemCode 规范化兑换码入口：去首尾空白，拒绝空码与超长码。
//
// 为什么在这里做：Redeem 在库里是**精确匹配**（`WHERE code = $1`）。
// 玩家从输入框/剪贴板带进来的首尾空白会让一个有效码变成「无效」，
// 而客户端无从知道是空白的问题。大小写不动 —— 库里的码区分大小写，
// 擅自 ToUpper 会把小写码改成另一个码。
func normalizeRedeemCode(raw string) (string, error) {
	code := strings.TrimSpace(raw)
	if code == "" {
		return "", httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "兑换码不能为空")
	}
	if n := utf8.RuneCountInString(code); n > MaxRedeemCodeLen {
		return "", httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			fmt.Sprintf("兑换码过长（%d 个字符，最多 %d）", n, MaxRedeemCodeLen))
	}
	return code, nil
}
