// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 后台「停用关卡」必须真的对玩家生效。
//
// # 缺陷
//
// 管理端 `PUT /admin/levels/:id {"enabled": false}` 返回 200、列表上显示「停用」，
// 回执还声明 `applied_to_players=true`；但玩家侧读关卡的唯一入口
// （levelAuthorityCache.load）从不 SELECT `levels.enabled`，于是：
//
//   - `/config.levels[]` 照旧下发它（选关列表里还能点）；
//   - `POST /battle/token` 照旧给它开局（`PlayerLevel` 按 id 找到就返回）。
//
// 后台 UI 自己的确认框写的是「停用「X」？所有玩家都将无法进入这一关」，
// 而代码里没有任何东西在执行这句话 —— 运营按下确认后得到的是一个假象。
//
// # 为什么不是「把 enabled 当不可测的运营元数据」
//
// 同一张 levels 表的其它字段（base_hp / wave_count / 波次）都已经是玩家侧
// 权威（D1 表权威），只有 enabled 被漏下；同类开关在 redeem_codes /
// shop_items / tasks 上都是玩家可见的。这不是产品选择，是接线缺口。

import (
	"context"
	"errors"
	"testing"
)

func TestDisabledLevelIsClosedToPlayers(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 100})
	// 前置：启用态下玩家能开战。
	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("启用态下第 1 关应能开战：%v", err)
	}
	// t170 F1：同一玩家同时只能有一场进行中的战斗。这一局的凭证模拟已打完，
	// 否则下面「恢复启用后立刻可进入」会被它挡住。
	ts.exec(t, `UPDATE battle_tokens SET used_at = now() WHERE id = $1`, tp.TokenID)

	ts.exec(t, `UPDATE levels SET enabled = FALSE WHERE id = 1`)
	ts.InvalidatePlayerLevels()

	// 1) 选关列表（/config.levels）不得再下发停用关卡。
	cfg := ts.LoadGameConfig(ctx)
	for _, lv := range cfg.Levels {
		if lv.ID == 1 {
			t.Errorf("/config.levels 仍包含已停用的第 1 关（共 %d 关）", len(cfg.Levels))
		}
	}
	if len(cfg.Levels) == 0 {
		t.Errorf("/config.levels 为空：停用一关不应把整份关卡列表清空")
	}

	// 2) 不能进入：开战必须被拒，且是「关卡不存在」这一类而不是 500。
	if _, err := ts.StartBattle(ctx, uid, 1); !errors.Is(err, ErrNotFound) {
		t.Fatalf("停用的第 1 关仍能开战：err=%v（期望 ErrNotFound）", err)
	}

	// 3) 但已开出的战斗仍要能结算/放弃：停用是「不能进入」，不是「追回在途的局」。
	//    PlayerLevel 是在途路径（Settle/Abandon）读关卡的入口，必须保持可用。
	if _, err := ts.PlayerLevel(ctx, 1); err != nil {
		t.Fatalf("停用后在途战斗路径读不到关卡：%v", err)
	}

	// 4) 恢复启用后立刻可进入（写后失效）。
	ts.exec(t, `UPDATE levels SET enabled = TRUE WHERE id = 1`)
	ts.InvalidatePlayerLevels()
	if _, err := ts.StartBattle(ctx, uid, 1); err != nil {
		t.Fatalf("恢复启用后应能开战：%v", err)
	}
}
