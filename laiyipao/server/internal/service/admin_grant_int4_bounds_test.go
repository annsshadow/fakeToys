// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 后台发币的 int4 边界。
//
// # 缺陷
//
// `MaxAdminGrantAmount = 1e12` 是「手滑防线」，但它按 int64 定：
// user_wallets 里只有 coin 是 BIGINT，gem / energy / keys 都是 INTEGER。
// 于是 3e9（远小于 1e12，校验通过）交给 PG，赋值时 int4 溢出：
//
//	ERROR: integer out of range (SQLSTATE 22003)
//
// 22003 不在任何业务哨兵名单里 → 500「服务内部错误」。这正是那个上限
// 想要避免的形态：运营手滑粘贴一个大数，得到的是「服务端坏了」。
//
// 更隐蔽的一层：单次金额合法、余额叠加后溢出（余额 2^31-2 再发 2），
// 只看入参上限是拦不住的，判据必须落在**运算结果**上。
//
// # 修法
//
// 在 grantWallet 的条件 UPDATE 里给 int4 列加「结果必须装得下」的条件
// （与扣减时的 `col >= need` 同构），0 行映射成 ErrBadInput。

import (
	"context"
	"errors"
	"math"
	"testing"
)

func TestAdminGrantCurrencyRejectsInt4Overflow(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	// ① 单次金额超过 int4：gem 是 INTEGER，3e9 装不下。
	_, err := ts.AdminGrantCurrency(ctx, uid, "gem", 3_000_000_000)
	t.Logf("单次超列上限：%v", err)
	if !errors.Is(err, ErrBadInput) {
		t.Errorf("超过 int4 上限的发放应是 ErrBadInput（400），实际：%v", err)
	}

	// ② 单次合法但叠加溢出：先补到上限，再 +1。
	bal := int64(ts.scalar(t, ctx, `SELECT gem FROM user_wallets WHERE user_id = $1`, uid))
	if _, err := ts.AdminGrantCurrency(ctx, uid, "gem", int64(math.MaxInt32)-bal); err != nil {
		t.Fatalf("上限内的发放失败：%v", err)
	}
	_, err = ts.AdminGrantCurrency(ctx, uid, "gem", 1)
	t.Logf("余额叠加溢出：%v", err)
	if !errors.Is(err, ErrBadInput) {
		t.Errorf("余额叠加溢出应是 ErrBadInput（400），实际：%v", err)
	}

	// ③ 不误伤：coin 是 BIGINT，单次上限 1e12 应当成功。
	if _, err := ts.AdminGrantCurrency(ctx, uid, "coin", MaxAdminGrantAmount); err != nil {
		t.Errorf("coin 在单次上限内的发放不应失败：%v", err)
	}
}
