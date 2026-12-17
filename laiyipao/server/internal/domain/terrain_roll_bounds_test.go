// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

// terrainRoll 的入参边界与取值稳定性。
//
// 背景（CodeQL: Incorrect conversion between integer types）：旧实现把 int
// 直接转 uint32，负数与 >2^32 的值被静默回绕（-1 与 4294967295 得到同一个
// 散列）。本机是 64 位，回绕不会自然报错，所以判据必须落在**边界值**上：
// 越界输入要被明确拒绝，有效范围内的取值要与旧实现逐值相同。

import (
	"math"
	"testing"
)

// TestTerrainRollRejectsUnrepresentableIDs 钉住「越界即拒绝」。
func TestTerrainRollRejectsUnrepresentableIDs(t *testing.T) {
	reject := []int{-1, -1000, math.MinInt32}
	// 32 位平台上这些值 int 根本装不下（跳过），64 位平台上它们必须被拒。
	for _, v := range []int64{int64(math.MaxInt32) + 1, math.MaxInt64} {
		if v <= int64(math.MaxInt) {
			reject = append(reject, int(v))
		}
	}
	for _, id := range reject {
		if got, ok := terrainRoll(id); ok {
			t.Errorf("terrainRoll(%d) = 0x%08X, true；越界输入必须明确拒绝，不能 uint32 回绕", id, got)
		}
	}

	for _, id := range []int{0, 1, 42, TotalLevels, math.MaxInt32} {
		if _, ok := terrainRoll(id); !ok {
			t.Errorf("terrainRoll(%d) 被拒绝；它是可表示的合法输入", id)
		}
	}
}

// TestTerrainRollGoldenValues 锁住有效范围内的取值。
//
// 期望值由**改前**的公式逐值算出：地形的分布已经写进 100 关的 terrain 字段，
// 而回放哈希按关卡配置计算 —— 取值一变，历史战报全部无法验真。
func TestTerrainRollGoldenValues(t *testing.T) {
	golden := map[int]uint32{
		0:             0x00000000,
		1:             0x11FD02EB,
		2:             0xBB2AAFDE,
		42:            0x664BE990,
		99:            0x067F4525,
		1000:          0x592827CB,
		1 << 30:       0x6F726B3C,
		math.MaxInt32: 0xF9EA61CD,
	}
	for id, want := range golden {
		got, ok := terrainRoll(id)
		if !ok {
			t.Fatalf("terrainRoll(%d) 被拒绝", id)
		}
		if got != want {
			t.Errorf("terrainRoll(%d) = 0x%08X，期望 0x%08X（有效范围取值必须逐值不变）", id, got, want)
		}
	}
}
