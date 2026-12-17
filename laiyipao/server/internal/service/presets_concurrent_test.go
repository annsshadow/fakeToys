// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"sync"
	"testing"
)

// 并发「设为当前」不得报错，且最终恰好一个 current。
//
// # 缺陷
//
// SetCurrentPreset 是「先清 current、再置位」两条语句。唯一部分索引
// `idx_user_presets_current ON user_presets (user_id) WHERE is_current`
// 只保证最终只有一个 current，**不保证两条语句之间不冲突**：
//
//	Tx1: 清 current（锁住旧行）→ 置 A 为 current → 提交
//	Tx2: 清 current 的扫描在 Tx1 提交前完成（看不到 A）→ 置 B
//	     → 唯一索引里已有 A → 23505 → 上层兜底成 500
//
// 玩家在两个设备（或连点两下）同时切换预设就会撞上；失败的那次
// 既没切成功，也没有可读的错误。
func TestSetCurrentPresetConcurrent(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	a, err := ts.SaveCurrentPreset(ctx, uid, "A")
	if err != nil {
		t.Fatalf("建预设 A 失败：%v", err)
	}
	b, err := ts.SaveCurrentPreset(ctx, uid, "B")
	if err != nil {
		t.Fatalf("建预设 B 失败：%v", err)
	}

	const rounds = 20
	var wg sync.WaitGroup
	errs := make(chan error, rounds*2)
	for i := 0; i < rounds; i++ {
		wg.Add(2)
		go func() {
			defer wg.Done()
			_, err := ts.SetCurrentPreset(ctx, uid, a.ID)
			errs <- err
		}()
		go func() {
			defer wg.Done()
			_, err := ts.SetCurrentPreset(ctx, uid, b.ID)
			errs <- err
		}()
	}
	wg.Wait()
	close(errs)

	var failed int
	var first error
	for err := range errs {
		if err != nil {
			failed++
			if first == nil {
				first = err
			}
		}
	}
	if failed > 0 {
		t.Fatalf("%d/%d 次并发设为当前失败，第一条：%v", failed, rounds*2, first)
	}

	var cur int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM user_presets WHERE user_id = $1 AND is_current`, uid).Scan(&cur); err != nil {
		t.Fatalf("读 current 行数失败：%v", err)
	}
	if cur != 1 {
		t.Fatalf("最终应恰好一个 current，实际 %d", cur)
	}
}
