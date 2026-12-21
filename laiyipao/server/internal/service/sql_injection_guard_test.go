// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 榜单 kind 是唯一会进入 SQL **标识符位置**的请求参数：
// 路由层先用 leaderboardKinds 白名单校验（非法值 400），service 侧再用
// switch/if 二次收敛。这个用例钉住第二道防线：任意 payload 都必须落到
// 白名单字面量；一旦有人把 kind 直接拼进 SQL，下面的精确断言立刻变红。

import (
	"testing"
)

func TestLeaderboardSQLHelpersNeverEchoInput(t *testing.T) {
	const want = `SELECT user_id, level_exp::bigint AS score FROM user_progress`
	payloads := []string{
		`x'; DROP TABLE users; --`,
		`level_exp; DELETE FROM users`,
		`level_exp) UNION SELECT token FROM user_tokens --`,
		`power OR 1=1`,
		`level_exp, (SELECT pg_sleep(10))`,
		`level_exp
--`,
	}
	for _, kind := range payloads {
		col, part := leaderboardScoreColumn(kind)
		if col != "level_exp" || part != "" {
			t.Errorf("leaderboardScoreColumn(%q) = %q, %q；未知 kind 必须收敛到 power 分支", kind, col, part)
		}
		if got := leaderboardOrderSQL(kind); got != "DESC" {
			t.Errorf("leaderboardOrderSQL(%q) = %q；未知 kind 必须收敛到 DESC", kind, got)
		}
		sql := leaderboardScoresSQL(kind)
		if sql != want {
			t.Errorf("leaderboardScoresSQL(%q) = %q，want %q", kind, sql, want)
		}
	}
}
