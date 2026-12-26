// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"reflect"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// TestReplayStatsMismatches 钉住「哈希相符时战绩比对」的口径：
// 计数器精确、score 有 5%+100 余量、duration 只查上限。
//
// 为什么口径要分字段：哈希相符说明事件流一致，kills/leaked/hp 是
// 引擎计数器，不可能不同；score 与 duration 来自客户端不同来源
// （公式同源但可能缓存旧 config；墙钟 vs 50ms 逻辑时钟），
// 一刀切精确相等会把诚实的卡顿玩家误拒。
func TestReplayStatsMismatches(t *testing.T) {
	stats := domain.ReplayStats{
		Kills: 12, Leaked: 2, Score: 1000, Waves: 3, DurationMs: 60_000, HPLeft: 350,
		Reactions: 4, Win: false,
	}
	ok := domain.SettleInput{
		Kills: 12, Leaked: 2, Score: 1000, DurationMs: 60_000, HPLeft: 350, Reactions: 4,
	}
	if got := replayStatsMismatches(ok, stats); len(got) != 0 {
		t.Fatalf("一致的上报不应有不符字段，got %v", got)
	}

	cases := []struct {
		name string
		mut  func(*domain.SettleInput)
		want []string
	}{
		{"result 败局改报 win", func(in *domain.SettleInput) { in.Result = "win" }, []string{"result"}},
		{"kills", func(in *domain.SettleInput) { in.Kills++ }, []string{"kills"}},
		{"leaked", func(in *domain.SettleInput) { in.Leaked++ }, []string{"leaked"}},
		{"hp_left", func(in *domain.SettleInput) { in.HPLeft-- }, []string{"hp_left"}},
		// reactions 是引擎计数器，精确相等：它同时进入 loot 与任务进度，
		// 上界内的多报就是凭空多拿奖励（t174）。
		{"reactions", func(in *domain.SettleInput) { in.Reactions++ }, []string{"reactions"}},
		{"reactions 少报", func(in *domain.SettleInput) { in.Reactions-- }, []string{"reactions"}},
		// score 余量 = max(5%, 100)：computed=1000 时余量 100。
		{"score 余量内", func(in *domain.SettleInput) { in.Score += 100 }, nil},
		{"score 超余量", func(in *domain.SettleInput) { in.Score += 101 }, []string{"score"}},
		// 少报分数只会少拿奖励，没有作弊收益，不查下限。
		{"score 少报", func(in *domain.SettleInput) { in.Score -= 500 }, nil},
		// duration 只查上限：2x + 30s = 150s。
		{"duration 上限内", func(in *domain.SettleInput) { in.DurationMs = 150_000 }, nil},
		{"duration 超上限", func(in *domain.SettleInput) { in.DurationMs = 150_001 }, []string{"duration_ms"}},
		{"duration 少报", func(in *domain.SettleInput) { in.DurationMs = 1 }, nil},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			in := ok
			c.mut(&in)
			if got := replayStatsMismatches(in, stats); !reflect.DeepEqual(got, c.want) {
				t.Fatalf("got %v, want %v", got, c.want)
			}
		})
	}

	// 5% 分支：分数上万时余量按比例增长（10000/20 = 500 > 下限 100）。
	if got := scoreSlack(10_000); got != 500 {
		t.Fatalf("scoreSlack(10000)=%d, want 500", got)
	}

	// 引擎终态为胜利时，上报 lose 同样是 result 不符（不能靠 kills+leaked
	// 反推胜负：Leaked 是事件数）。
	won := stats
	won.Win = true
	lose := ok
	lose.Result = "lose"
	if got := replayStatsMismatches(lose, won); !reflect.DeepEqual(got, []string{"result"}) {
		t.Fatalf("引擎终态为 win 而上报 lose 应判 result 不符，got %v", got)
	}
	win := ok
	win.Result = "win"
	if got := replayStatsMismatches(win, won); len(got) != 0 {
		t.Fatalf("引擎终态与上报 result 一致时不应有不符字段，got %v", got)
	}
}

// t269 F2：waves 是展示字段（落 battles.wave_reached，只作战报与统计），
// 刻意不参与 conservation 比对。这里让两端口径差一整波，仍必须判为一致；
// 若将来把它纳入比对，这条会红，届时须先回答「它是否进入星级/掉落/胜利判定」。
func TestReplayStatsMismatchesIgnoresWaves(t *testing.T) {
	stats := domain.ReplayStats{Kills: 1, Waves: 5}
	in := domain.SettleInput{Kills: 1, WaveReached: 1}
	if got := replayStatsMismatches(in, stats); len(got) != 0 {
		t.Fatalf("waves 是展示字段，不应参与比对：got %v", got)
	}
}
