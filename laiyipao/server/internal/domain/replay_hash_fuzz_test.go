// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import "testing"

// C17 双引擎 / 权威回放哈希差分 fuzz：
// 旧（Join）与新（流式）哈希对任意事件流必须逐字节同构。
// seed 仅用最小集，不把 19.9MB 固定向量塞进 fuzz corpus。
func FuzzHashReplayEventsParity(f *testing.F) {
	f.Add("PFX", int64(1), "hit", int64(2), int64(3), int64(4))
	f.Add("PFX", int64(0), "leak", int64(0), int64(0), int64(5))
	f.Add("", int64(-1), "", int64(0), int64(0), int64(0))
	f.Fuzz(func(t *testing.T, prefix string, tick int64, typ string, a, b, c int64) {
		events := []ReplayEvent{{T: tick, Type: typ, A: a, B: b, C: c}}
		if got, want := hashReplayEvents(prefix, events), replayHashOld(prefix, events); got != want {
			t.Fatalf("hash parity broken: prefix=%q tick=%d typ=%q a=%d b=%d c=%d got=%x want=%x",
				prefix, tick, typ, a, b, c, got, want)
		}
	})
}
