// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"errors"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// settleInputAtStar 造一份合法上报：分数刚好跨过第 n 档星门槛（0 起）。
//
// 时长取 120s：第 1 关满分需 60s，30s 的额度只有 4422 分，
// 会把「跨门槛」的前提先裁掉（实测），120s 起额度足够。
func settleInputAtStar(gl domain.GeneratedLevel, n int) domain.SettleInput {
	return domain.SettleInput{
		Result: "lose", Score: gl.StarTargets[n], Kills: 0, Leaked: 0,
		HPLeft: int(gl.BaseHP), WaveReached: 1, DurationMs: 120_000,
		Shots: 1, Hits: 0, Reactions: 0, HeatMax: 0,
	}
}

func pureTestToken(gl domain.GeneratedLevel, now time.Time) domain.BattleToken {
	return domain.BattleToken{
		ID: 1, UserID: 1, LevelID: gl.ID, Seed: 12345,
		IssuedAt: now.Add(-time.Minute), ExpiresAt: now.Add(time.Hour),
	}
}

// t269 F1：score 余量内抬分不得提星。
//
// 场景：上报分刚好跨过 2 星门槛，而引擎核验分只低 1 分（远在 max(5%,100) 余量内）。
// 修前星级直接由上报分重算（battle.go:750-759），于是余量换来一整个星档与掉落；
// 修后星级/掉落都按核验分重算，但结算本身仍然成功（不因噪声误拒）。
func TestClampSettleToVerifiedScoreDoesNotRaiseStars(t *testing.T) {
	gl := domain.GenerateLevel(1)
	now := time.Now()
	tok := pureTestToken(gl, now)
	limits := domain.SettleLimits{MinDurationMs: 5000}

	in := settleInputAtStar(gl, 1)
	reported, err := domain.ValidateSettle(tok, gl, in, limits, now)
	if err != nil {
		t.Fatalf("前提不成立，上报本身被拒：%v", err)
	}
	if reported.Stars != 2 {
		t.Fatalf("前提不成立：上报分 %d 应为 2 星，实际 %d", in.Score, reported.Stars)
	}

	verified := domain.ReplayStats{Score: in.Score - 1} // 引擎分只低 1 分：远在余量内
	got, err := clampSettleToVerifiedScore(tok, gl, in, limits, reported, verified, now)
	if err != nil {
		t.Fatalf("钳制不应失败：%v", err)
	}
	if got.Stars != 1 {
		t.Fatalf("余量内抬分不得提星：核验分 %d 对应 1 星，实际拿到 %d 星", verified.Score, got.Stars)
	}
	if got.Score != verified.Score {
		t.Fatalf("分数应按核验值计：期望 %d，实际 %d", verified.Score, got.Score)
	}
	if got.Loot["coin"] >= reported.Loot["coin"] {
		t.Fatalf("掉落应随星级重算：上报 %v，钳制后 %v", reported.Loot, got.Loot)
	}

	// 核验分不低于上报分时不得改动（不能把合法局降级）。
	same, err := clampSettleToVerifiedScore(tok, gl, in, limits, reported,
		domain.ReplayStats{Score: in.Score + 10}, now)
	if err != nil {
		t.Fatalf("核验分更高时不应失败：%v", err)
	}
	if same.Stars != reported.Stars || same.Score != reported.Score || same.Loot["coin"] != reported.Loot["coin"] {
		t.Fatalf("核验分更高时不应改动：上报 %+v，得到 %+v", reported, same)
	}
}

// t308：结算的 now 已越过 token 有效期时，钳制路径必须与首次校验同结论：
// fail-closed 返回 ErrTokenExpired，而不是「保留上报结果继续发奖」。
//
// 生产代码里两者现在共用同一个 now（game.go 的 SettleBattle 只取一次时间），
// 所以不存在「首次校验通过、钳制时已过期」的窗口。
func TestClampSettleToVerifiedScoreFailsClosedWhenExpired(t *testing.T) {
	gl := domain.GenerateLevel(1)
	now := time.Now()
	expired := pureTestToken(gl, now.Add(-2*time.Hour)) // ExpiresAt = now-1h
	limits := domain.SettleLimits{MinDurationMs: 5000}

	in := settleInputAtStar(gl, 1)
	if _, err := domain.ValidateSettle(expired, gl, in, limits, now); !errors.Is(err, domain.ErrTokenExpired) {
		t.Fatalf("前提不成立：过期 token 的首次校验应返回 ErrTokenExpired，got %v", err)
	}
	reported := domain.SettleResult{Score: in.Score}
	got, err := clampSettleToVerifiedScore(expired, gl, in, limits, reported,
		domain.ReplayStats{Score: in.Score - 1}, now)
	if !errors.Is(err, domain.ErrTokenExpired) {
		t.Fatalf("过期时钳制必须 fail-closed（ErrTokenExpired），got %v（结果 %+v）", err, got)
	}
}
