// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"strings"
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// FuzzParseReplayReactionTimeline 对战报回放验真的辅助线索解析做 fuzz：
// 任意字节流都不能 panic；返回的线索必须满足「诚实空态」不变量。
// seed corpus 落盘于 testdata/fuzz/FuzzParseReplayReactionTimeline/。
func FuzzParseReplayReactionTimeline(f *testing.F) {
	seeds := []string{
		"",
		"null",
		"{}",
		`{"schema_version":"reaction-timeline-v1","events":[]}`,
		`{"schema_version":"reaction-timeline-v1","events":[{"wave":1,"tick":0,"reaction":"overload","enemy_uid":1,"damage":5}]}`,
		`{"schema_version":"wrong","events":[{"wave":1,"tick":0,"reaction":"overload","enemy_uid":1,"damage":5}]}`,
		`{"schema_version":"reaction-timeline-v1","events":[{"wave":0,"tick":0,"reaction":"","enemy_uid":0,"damage":0}]}`,
		`{"schema_version":"reaction-timeline-v1","events":"bad"}`,
	}
	for _, s := range seeds {
		f.Add([]byte(s))
	}
	f.Fuzz(func(t *testing.T, data []byte) {
		tl := parseReplayReactionTimeline(data)
		if tl.Events == nil {
			t.Fatalf("返回 events 必须非 nil：data=%q", data)
		}
		if tl.SchemaVersion != domain.ReactionTimelineSchemaVersion {
			t.Fatalf("schema=%q want=%q", tl.SchemaVersion, domain.ReactionTimelineSchemaVersion)
		}
		for i, ev := range tl.Events {
			if ev.Wave < 1 || ev.Tick < 0 || ev.Reaction == "" || ev.EnemyUID < 1 || ev.Damage < 0 {
				t.Fatalf("非空线索含非法事件[%d]=%+v：data=%q", i, ev, data)
			}
		}
	})
}

// FuzzParseCardPicks 对逗号分隔选牌序列的解析做 fuzz（结算输入的一部分）：
// 任意字符串都不能 panic；空输入返回 nil，非空输入输出元素数不超过分段数。
// seed corpus 落盘于 testdata/fuzz/FuzzParseCardPicks/。
func FuzzParseCardPicks(f *testing.F) {
	seeds := []string{
		"",
		"   ",
		"1",
		"1,2,3",
		"1, bad, 3,,",
		"-1,0,2147483647,99999999999999999999",
		strings.Repeat("1,", 64) + "1",
	}
	for _, s := range seeds {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, raw string) {
		got := parseCardPicks(raw)
		if strings.TrimSpace(raw) == "" {
			if got != nil {
				t.Fatalf("空输入应返回 nil，得到 %v", got)
			}
			return
		}
		if len(got) > len(strings.Split(raw, ",")) {
			t.Fatalf("输出元素数 %d 超过输入分段数 %d：raw=%q", len(got), len(strings.Split(raw, ",")), raw)
		}
	})
}
