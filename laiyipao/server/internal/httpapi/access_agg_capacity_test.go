// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// 访问聚合 top-N 的容量清理不得打断已有键的计数。
//
// # 缺陷
//
// `accessAgg.recordAccess` 的写法是「先看容量、再累加」：
//
//	if len(a.errByUID) >= accessErrTopCap { a.errByUID = map[int64]int64{} }
//	a.errByUID[uid]++
//
// 容量清理没有先判断这个 uid 是否**已经在表里**。一旦键数到达上限，
// 之后**每一个**错误请求都会先把整表清空：top-N 永远只剩 1 条，
// 而注释写的「丢的代价是 top-N 重新积累一个窗口」根本不会发生
// （下一笔又清空）。/metrics 的 `laiyipao_access_user_errors` 正是运维在
// 故障期用来定位「谁在被打」的唯一信号，恰好在最需要它的时候归零。
//
// 这与已修的 AdminUsersCountCache「容量清理在查找之前」是同一形状。
// 正确写法：只有要**插入新键**时才清理。

import (
	"fmt"
	"testing"
)

func TestAccessErrTopCapKeepsExistingKeys(t *testing.T) {
	a := newAccessAgg()
	for i := int64(1); i <= int64(accessErrTopCap); i++ {
		a.recordAccess("user", 500, i)
	}
	a.mu.Lock()
	n := len(a.errByUID)
	a.mu.Unlock()
	if n != accessErrTopCap {
		t.Fatalf("前置：灌满后应有 %d 个键，实际 %d", accessErrTopCap, n)
	}

	// 已存在的键再来一次错误：计数加一，其它键不受影响。
	a.recordAccess("user", 500, 1)
	a.mu.Lock()
	got, after := a.errByUID[1], len(a.errByUID)
	a.mu.Unlock()
	if got != 2 {
		t.Fatalf("已存在键的计数被容量清理打断：user#1=%d，期望 2", got)
	}
	if after != n {
		t.Fatalf("为已存在的键计数不应清表：键数 %d → %d", n, after)
	}

	// 新键仍受上限约束（插入新键时才清理，键数不超过上限）。
	a.recordAccess("user", 500, int64(accessErrTopCap)+1)
	a.mu.Lock()
	afterNew := len(a.errByUID)
	a.mu.Unlock()
	if afterNew > accessErrTopCap {
		t.Fatalf("键数 %d 超过上限 %d（%s）", afterNew, accessErrTopCap, fmt.Sprint(afterNew))
	}
}
