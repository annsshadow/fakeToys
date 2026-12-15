// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

import "strings"

// replayHashOld 是第 95 轮优化前的参考实现，只供差分测试使用。
// 它把每条事件的 String() 收进切片、Join 后整串哈希；
// 生产 hashReplayEvents 必须与其逐字节等价（否则 replay_hash 漂移）。
func replayHashOld(prefix string, events []ReplayEvent) uint64 {
	parts := make([]string, 0, len(events))
	for _, r := range events {
		parts = append(parts, r.String())
	}
	return fnv1a64(prefix + ";" + strings.Join(parts, ";"))
}
