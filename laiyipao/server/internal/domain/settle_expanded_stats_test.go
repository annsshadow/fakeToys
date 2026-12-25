// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import (
	"errors"
	"testing"
	"time"
)

// t174 ①：reactions 进入重算比对口径后，前置校验必须能看见它
// —— 负数拒绝、上界检查、合法值进入 loot。
func TestSettleReactionsValidation(t *testing.T) {
	gl := GenerateLevel(1)

	t.Run("负数被拒", func(t *testing.T) {
		tok := newTestToken(1)
		in := winInput(gl)
		in.Reactions = -1
		_, err := ValidateSettle(tok, gl, in, testLimits(), time.Now())
		if !errors.Is(err, ErrTooManyReactions) {
			t.Errorf("负数 reactions 应返回 ErrTooManyReactions，实际 %v", err)
		}
	})

	t.Run("超理论上限被拒", func(t *testing.T) {
		tok := newTestToken(1)
		in := winInput(gl)
		in.Reactions = 1 << 20 // 远超 shots*8 与 maxKills*20 的上界
		_, err := ValidateSettle(tok, gl, in, testLimits(), time.Now())
		if !errors.Is(err, ErrTooManyReactions) {
			t.Errorf("reactions 超过理论上限应返回 ErrTooManyReactions，实际 %v", err)
		}
	})

	t.Run("一致输入放行", func(t *testing.T) {
		tok := newTestToken(1)
		_, err := ValidateSettle(tok, gl, winInput(gl), testLimits(), time.Now())
		if err != nil {
			t.Fatalf("winInput 应放行，实际 %v", err)
		}
	})
}
