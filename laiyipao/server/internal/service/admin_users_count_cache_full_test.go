// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"fmt"
	"testing"
	"time"
)

// 缓存已满时命中已有 key 不应重新加载。
//
// 旧实现把「len(entries) >= max 就清空整表」放在查找 key 之前：一旦
// 64 个筛选组合被填满（关键词是自由文本，运营很容易试用超过 64 个），
// 接下来请求任意一个「已缓存」的组合都会先把整表清空，命中变成未命中，
// 触发一次 COUNT(*) 全表查询。这里用纯内存 loader 调用次数证伪。
func TestAdminUsersCountCacheFullKeepsExistingKey(t *testing.T) {
	c := &adminUsersCountCache{}
	ctx := context.Background()
	now := time.Now()
	ttl := 5 * time.Minute

	for i := 0; i < adminUsersCountCacheMaxKeys; i++ {
		key := fmt.Sprintf("filter-%d", i)
		if _, err := c.getOrLoad(ctx, now, ttl, key, func(context.Context) (int64, error) {
			return int64(i), nil
		}); err != nil {
			t.Fatalf("fill key %s: %v", key, err)
		}
	}
	c.mu.Lock()
	filled := len(c.entries)
	c.mu.Unlock()
	if filled != adminUsersCountCacheMaxKeys {
		t.Fatalf("填满后 entries=%d，期望 %d", filled, adminUsersCountCacheMaxKeys)
	}

	// 再请求一个已缓存的 key：命中则 loader 不该被调用。
	// 缓存条目的 at 记录的是加载完成时刻（time.Now），不是填表时传入的 now；
	// 推进探针时钟，避免把「时钟早于写入时刻」误当成过期。
	called := 0
	hitNow := time.Now().Add(time.Second)
	got, err := c.getOrLoad(ctx, hitNow, ttl, "filter-0", func(context.Context) (int64, error) {
		called++
		return 999, nil
	})
	if err != nil {
		t.Fatalf("命中已有 key: %v", err)
	}
	if called != 0 {
		t.Fatalf("缓存已满时命中已有 key 不应重新加载，loader 被调用 %d 次（命中被清空整表打成未命中）", called)
	}
	if got != 0 {
		t.Fatalf("期望命中缓存值 0，得到 %d", got)
	}
}

// 新增第 65 个 key 时仍应触发清理，保持 entries 不无限增长的语义。
func TestAdminUsersCountCacheFullEvictsOnNewKey(t *testing.T) {
	c := &adminUsersCountCache{}
	ctx := context.Background()
	now := time.Now()
	ttl := 5 * time.Minute

	for i := 0; i < adminUsersCountCacheMaxKeys; i++ {
		key := fmt.Sprintf("filter-%d", i)
		if _, err := c.getOrLoad(ctx, now, ttl, key, func(context.Context) (int64, error) {
			return int64(i), nil
		}); err != nil {
			t.Fatalf("fill key %s: %v", key, err)
		}
	}

	if _, err := c.getOrLoad(ctx, now, ttl, "brand-new", func(context.Context) (int64, error) {
		return 42, nil
	}); err != nil {
		t.Fatalf("新增 key: %v", err)
	}
	c.mu.Lock()
	after := len(c.entries)
	_, hasNew := c.entries["brand-new"]
	c.mu.Unlock()
	if !hasNew {
		t.Fatal("新增 key 应进入缓存")
	}
	if after >= adminUsersCountCacheMaxKeys {
		t.Fatalf("新增 key 触发清理后 entries=%d，应小于上限 %d", after, adminUsersCountCacheMaxKeys)
	}
}
