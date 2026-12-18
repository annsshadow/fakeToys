// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// C5：离线收益的「结算时钟」与「落库时钟」必须同源。
//
// 旧实现：结算用 Go 的 time.Now()（economy.go:723/:760），落库用 DB 的 now()
// （:770）。两钟有偏差时（DB 快）last_claim_at 落在未来，下一次 elapsed<0 被夹成
// 0，这段时间的挂机收益被吞。
//
// 判据用注入时钟：把 nowFunc 固定在 2020 年，旧实现的 status 会用真实时间（2026）
// 算出远超上限的 elapsed，落库也会写真实时间；新实现两处都用注入值。

import (
	"context"
	"testing"
	"time"
)

func TestOfflineRewardUsesInjectedClock(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	fixed := time.Date(2020, 1, 2, 3, 0, 0, 0, time.UTC)
	prev := nowFunc
	nowFunc = func() time.Time { return fixed }
	t.Cleanup(func() { nowFunc = prev })

	ts.exec(t, `UPDATE offline_rewards SET last_claim_at = $2 WHERE user_id = $1`,
		uid, fixed.Add(-2*time.Hour))

	st, err := ts.OfflineRewardStatus(ctx, uid)
	if err != nil {
		t.Fatalf("OfflineRewardStatus 失败：%v", err)
	}
	if st.ElapsedHours != 2 {
		t.Errorf("状态结算没有用注入时钟：elapsed=%.3fh，期望 2（旧实现用真实时间）", st.ElapsedHours)
	}

	reward, err := ts.ClaimOfflineReward(ctx, uid)
	if err != nil {
		t.Fatalf("ClaimOfflineReward 失败：%v", err)
	}
	if reward["coin"] != st.Coin {
		t.Errorf("领取与展示不一致：claim=%d status=%d", reward["coin"], st.Coin)
	}

	// 落库必须与结算同一个时钟：DB 的 now() 是真实时间，会与注入值差数年。
	var stored time.Time
	if err := ts.pool.QueryRow(ctx,
		`SELECT last_claim_at FROM offline_rewards WHERE user_id = $1`, uid).Scan(&stored); err != nil {
		t.Fatalf("读 last_claim_at 失败：%v", err)
	}
	if !stored.Equal(fixed) {
		t.Errorf("落库时钟与结算时钟不同源：stored=%s，期望注入值 %s（DB now() 会给出真实时间）",
			stored.UTC(), fixed)
	}
}
