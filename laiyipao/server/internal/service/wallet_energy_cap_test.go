// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 被动体力回复不得回收「上限之上的体力」。
//
// # 缺陷
//
// 回复语句是：
//
//	energy = LEAST(120, energy + n)
//
// LEAST 是**整体夹取**，不是「只限制回复量」：体力一旦高于 120，下一次回复
// 会把余额**降到** 120。而 >120 的体力是真实存在的来源：
//
//	商城「体力补给」 +30、签到第 7 天 +50、任务奖励、邮件、后台发放
//
// 于是玩家在接近满体力时买体力，6 分钟后再进游戏，多出来的部分被静默删掉。
// 只读投影（LoadWalletReadOnly）用同一个 LEAST，后台看到的也是被夹过的值。
//
// 正确语义：被动回复只负责把体力**补到**上限，超出的部分不动：
//
//	energy + LEAST(n, GREATEST(0, cap - energy))
//	等价于 GREATEST(energy, LEAST(cap, energy + n))

import (
	"context"
	"testing"
)

func TestRegenDoesNotClampEnergyAboveCap(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	// 12 分钟 = 2 个回复间隔；140 > 上限 120。
	ts.exec(t, `UPDATE user_wallets
	               SET energy = 140, energy_updated_at = now() - interval '12 minutes'
	             WHERE user_id = $1`, uid)

	// 只读投影先查（它不写库，不会污染下面的判据）。
	ro, err := ts.LoadWalletReadOnly(ctx, uid)
	if err != nil {
		t.Fatalf("只读投影失败：%v", err)
	}
	if ro.Energy < 140 {
		t.Errorf("只读投影显示 %d 点体力，低于实际余额 140", ro.Energy)
	}

	w := ts.wallet(t, ctx, uid)
	if w.Energy < 140 {
		t.Errorf("被动回复把已有的 140 点体力吞掉：现在 %d（上限只该限制回复量，不该回收超额）", w.Energy)
	}

	// 不误伤：上限内的回复照常 +n。
	ts.exec(t, `UPDATE user_wallets
	               SET energy = 110, energy_updated_at = now() - interval '12 minutes'
	             WHERE user_id = $1`, uid)
	if w := ts.wallet(t, ctx, uid); w.Energy != 112 {
		t.Errorf("上限内回复应为 110+2=112，实际 %d", w.Energy)
	}
}
