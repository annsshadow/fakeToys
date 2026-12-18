// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import (
	"bytes"
	"encoding/json"
	"testing"
)

// FuzzReactionTimelineUnmarshal 对逐次反应时间线（战报解析 wire 契约）做 fuzz：
// 任意字节流都不能 panic；能成功反序列化的输入必须满足归一化不变量。
// seed corpus 落盘于 testdata/fuzz/FuzzReactionTimelineUnmarshal/。
func FuzzReactionTimelineUnmarshal(f *testing.F) {
	seeds := []string{
		"",
		"null",
		"[]",
		"{}",
		`{"schema_version":"reaction-timeline-v1","events":[],"truncated":false,"total":0}`,
		`[{"wave":1,"tick":0,"reaction":"overload","enemy_uid":1,"damage":5}]`,
		`{"schema_version":"reaction-timeline-v1","events":[{"wave":2,"tick":3,"reaction":"burn","enemy_uid":4,"damage":6}]}`,
		`{"events":"not-an-array"}`,
		`[{"wave":-1,"tick":-1,"reaction":"","enemy_uid":0,"damage":-1}]`,
		`[null]`,
	}
	for _, s := range seeds {
		f.Add([]byte(s))
	}
	f.Fuzz(func(t *testing.T, data []byte) {
		var tl ReactionTimeline
		if err := json.Unmarshal(data, &tl); err != nil {
			return // 非法输入被拒绝属预期
		}
		if tl.Events == nil {
			t.Fatalf("成功反序列化后 events 必须非 nil：data=%q", data)
		}
		trimmed := bytes.TrimSpace(data)
		if len(trimmed) > 0 && trimmed[0] == '[' {
			// 数组形状走 UnmarshalJSON 的规范化分支：schema/total 由实现回填。
			if tl.SchemaVersion != ReactionTimelineSchemaVersion {
				t.Fatalf("数组形状 schema=%q want=%q", tl.SchemaVersion, ReactionTimelineSchemaVersion)
			}
			if tl.Total != len(tl.Events) {
				t.Fatalf("数组形状 total=%d want=%d", tl.Total, len(tl.Events))
			}
		}
	})
}
