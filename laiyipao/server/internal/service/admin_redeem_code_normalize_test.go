// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"strings"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// 建码入参的规范化必须在 SQL 之前：连接池坏掉时，非法码应报
// ErrBadInput（可分类的 400），而不是先撞上连接错误变成 500。
func TestAdminCreateRedeemCodeRejectsInvalidCodeBeforeSQL(t *testing.T) {
	ts := openBrokenService(t)
	ctx := context.Background()

	for _, code := range []string{"", "   ", strings.Repeat("A", domain.MaxRedeemCodeLen+1)} {
		_, err := ts.AdminCreateRedeemCode(ctx, code, map[string]int{"coin": 1}, 1, nil)
		if !errors.Is(err, ErrBadInput) {
			t.Errorf("%q 应返回 ErrBadInput（先于 SQL），实际 %v", code, err)
		}
	}
}
