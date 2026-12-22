// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"errors"
	"fmt"
	"strings"
	"unicode/utf8"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/httpapi/httperr"
)

// MaxRedeemCodeLen 兑换码长度上限（按字符数）。
//
// 实现与建码侧共用 domain.NormalizeRedeemCode：两条路径必须是同一套规则。
const MaxRedeemCodeLen = domain.MaxRedeemCodeLen

// normalizeRedeemCode 规范化兑换码入口：去首尾空白，拒绝空码与超长码。
//
// 为什么在这里做：Redeem 在库里是**精确匹配**（`WHERE code = $1`）。
// 玩家从输入框/剪贴板带进来的首尾空白会让一个有效码变成「无效」，
// 而客户端无从知道是空白的问题。大小写不动 —— 库里的码区分大小写，
// 擅自 ToUpper 会把小写码改成另一个码。
//
// 规则本体在 domain（后台建码也用它），这里只负责把错误翻成对外的
// 400/bad_input 文案。
func normalizeRedeemCode(raw string) (string, error) {
	code, err := domain.NormalizeRedeemCode(raw)
	if err == nil {
		return code, nil
	}
	switch {
	case errors.Is(err, domain.ErrRedeemCodeEmpty):
		return "", httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "兑换码不能为空")
	case errors.Is(err, domain.ErrRedeemCodeTooLong):
		return "", httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			fmt.Sprintf("兑换码过长（%d 个字符，最多 %d）",
				utf8.RuneCountInString(strings.TrimSpace(raw)), MaxRedeemCodeLen))
	default:
		// 新增的错误类型不静默归成「不能为空」：如实透出，由上层分类。
		return "", err
	}
}
