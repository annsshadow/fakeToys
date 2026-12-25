// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"errors"
	"strings"
	"testing"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

// TestNormalizeRedeemCode 钉住 F3（t167）：兑换码入口的规范化。
//
// 纯逻辑用例，不碰数据库：库里的码是精确匹配，空白/空串/超长必须在
// 到达 SQL 之前被处理掉。
func TestNormalizeRedeemCode(t *testing.T) {
	t.Run("去首尾空白", func(t *testing.T) {
		for _, raw := range []string{" ABC ", "\tABC\n", "  ABC"} {
			got, err := normalizeRedeemCode(raw)
			if err != nil {
				t.Fatalf("%q 应被接受：%v", raw, err)
			}
			if got != "ABC" {
				t.Errorf("%q 规范化后 = %q，期望 ABC", raw, got)
			}
		}
	})

	t.Run("不改大小写", func(t *testing.T) {
		got, err := normalizeRedeemCode(" abC-1 ")
		if err != nil {
			t.Fatalf("应被接受：%v", err)
		}
		if got != "abC-1" {
			t.Errorf("大小写被改了：%q", got)
		}
	})

	t.Run("空串与纯空白被拒", func(t *testing.T) {
		for _, raw := range []string{"", " ", "\t\n "} {
			_, err := normalizeRedeemCode(raw)
			wantBadInput(t, err)
		}
	})

	t.Run("超长被拒", func(t *testing.T) {
		_, err := normalizeRedeemCode(strings.Repeat("A", MaxRedeemCodeLen+1))
		wantBadInput(t, err)
		// 多字节字符按字符数计：上限个汉字应可接受。
		if _, err := normalizeRedeemCode(strings.Repeat("码", MaxRedeemCodeLen)); err != nil {
			t.Errorf("%d 个汉字应可接受：%v", MaxRedeemCodeLen, err)
		}
	})

	t.Run("上限本身可接受", func(t *testing.T) {
		if _, err := normalizeRedeemCode(strings.Repeat("A", MaxRedeemCodeLen)); err != nil {
			t.Errorf("恰好 %d 个字符应可接受：%v", MaxRedeemCodeLen, err)
		}
	})
}

// wantBadInput 断言是 400 + bad_input 的对外错误。
func wantBadInput(t *testing.T, err error) {
	t.Helper()
	if err == nil {
		t.Fatal("应被拒绝却通过了")
	}
	var he *httperr.Error
	if !errors.As(err, &he) {
		t.Fatalf("应是 *httperr.Error，实际 %T：%v", err, err)
	}
	if he.Status != fiber.StatusBadRequest || he.Code != httperr.CodeBadInput {
		t.Errorf("应是 400/bad_input，实际 %d/%s", he.Status, he.Code)
	}
}
