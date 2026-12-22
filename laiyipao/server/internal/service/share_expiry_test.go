// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"errors"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// TestResolveShareExpired 生成日距今满 TTL → 解析返回 ErrShareCodeExpired（t517）。
// 旧实现无过期判断会返回成功（红）；接线后返回过期哨兵（绿）。
func TestResolveShareExpired(t *testing.T) {
	svc := newShareSvc(t)
	svc.Cfg().ShareCodeTTLDays = 30
	ctx := context.Background()

	// 直接构造业务日=2026-11-19 的合法签名码（生成端点用真实时钟，无法注入旧业务日）。
	code, err := domain.EncodeShareCode(svc.Cfg().ShareSignKey, domain.ShareCodePayload{
		LevelID: 7, UserID: 42, BusinessDay: "2026-11-19",
	})
	if err != nil {
		t.Fatal(err)
	}

	// 解析时刻 = 2026-12-19（业务日差恰好 30 天）→ 过期。
	prev := nowFunc
	nowFunc = func() time.Time { return time.Date(2026, 12, 19, 12, 0, 0, 0, time.UTC) }
	defer func() { nowFunc = prev }()

	_, err = svc.ResolveShareCard(ctx, 99, code)
	if !errors.Is(err, domain.ErrShareCodeExpired) {
		t.Fatalf("满 30 天应返回 ErrShareCodeExpired，实际 %v", err)
	}
}

// TestResolveShareNotExpired 第 29 天仍可解析成功；验证不是「一律过期」。
func TestResolveShareNotExpired(t *testing.T) {
	svc := newShareSvc(t)
	svc.Cfg().ShareCodeTTLDays = 30
	ctx := context.Background()

	// 业务日=2026-11-20，解析时刻 2026-12-19 → 差 29 天，未过期。
	code, err := domain.EncodeShareCode(svc.Cfg().ShareSignKey, domain.ShareCodePayload{
		LevelID: 7, UserID: 42, BusinessDay: "2026-11-20",
	})
	if err != nil {
		t.Fatal(err)
	}
	prev := nowFunc
	nowFunc = func() time.Time { return time.Date(2026, 12, 19, 12, 0, 0, 0, time.UTC) }
	defer func() { nowFunc = prev }()

	got, err := svc.ResolveShareCard(ctx, 99, code)
	if err != nil {
		t.Fatalf("第 29 天应仍可解析，实际 %v", err)
	}
	if got.LevelID != 7 {
		t.Fatalf("解析关卡=%d，期望 7", got.LevelID)
	}
}

// TestResolveShareTTLOffCompat TTL<=0 关闭过期 —— 旧码（任意旧业务日）与测试档都能解析。
func TestResolveShareTTLOffCompat(t *testing.T) {
	svc := newShareSvc(t)
	svc.Cfg().ShareCodeTTLDays = 0 // 关闭
	ctx := context.Background()

	// 极旧业务日的合法码；TTL 关闭时无论多久都应可解析（旧码兼容档）。
	code, err := domain.EncodeShareCode(svc.Cfg().ShareSignKey, domain.ShareCodePayload{
		LevelID: 7, UserID: 42, BusinessDay: "2020-01-01",
	})
	if err != nil {
		t.Fatal(err)
	}
	prev := nowFunc
	nowFunc = func() time.Time { return time.Date(2026, 12, 19, 12, 0, 0, 0, time.UTC) }
	defer func() { nowFunc = prev }()

	if _, err := svc.ResolveShareCard(ctx, 99, code); err != nil {
		t.Fatalf("TTL 关闭时旧码应仍可解析，实际 %v", err)
	}
}

// TestResolveShareFutureBusinessDay 未来业务日（时钟回拨/跨区构造）不误判过期。
func TestResolveShareFutureBusinessDay(t *testing.T) {
	svc := newShareSvc(t)
	svc.Cfg().ShareCodeTTLDays = 30
	ctx := context.Background()
	// 直接构造一个业务日在未来的 payload 码（签名合法）。
	code, err := domain.EncodeShareCode(svc.Cfg().ShareSignKey, domain.ShareCodePayload{
		LevelID: 7, UserID: 42, BusinessDay: "2026-12-20",
	})
	if err != nil {
		t.Fatal(err)
	}
	prev := nowFunc
	nowFunc = func() time.Time { return time.Date(2026, 12, 19, 12, 0, 0, 0, time.UTC) }
	defer func() { nowFunc = prev }()
	if _, err := svc.ResolveShareCard(ctx, 99, code); err != nil {
		t.Fatalf("未来业务日不应判过期，实际 %v", err)
	}
}
