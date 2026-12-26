// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// newShareSvc 构造一个零值 Service（不连库），注入测试签名密钥。
// PlayerLevel 在 levelAuthority=nil 时走 domain.CachedLevel（纯内存）。
func newShareSvc(t *testing.T) *Service {
	t.Helper()
	svc := &Service{}
	svc.Cfg().ShareSignKey = "test-sign-key-not-a-real-secret"
	return svc
}

// TestShareCodeRoundTrip 有效码往返：生成→解析得到同一关卡；跟随的 user_id 是分享者。
func TestShareCodeRoundTrip(t *testing.T) {
	svc := newShareSvc(t)
	ctx := context.Background()
	const levelID = 7
	const sharerID int64 = 42

	card, err := svc.GenerateShareCard(ctx, sharerID, levelID)
	if err != nil {
		t.Fatalf("生成分享卡片失败: %v", err)
	}
	if card.Code == "" || strings.Contains(card.Code, ".") == false {
		t.Fatalf("分享码格式应为 body.sig，实际 %q", card.Code)
	}
	if card.LevelID != levelID || card.Title == "" {
		t.Fatalf("卡片关卡摘要不完整: %+v", card)
	}

	got, err := svc.ResolveShareCard(ctx, 99, card.Code) // 解析者=99 与分享者=42 不同
	if err != nil {
		t.Fatalf("解析分享码失败: %v", err)
	}
	if got.LevelID != levelID {
		t.Fatalf("解析关卡 = %d，期望 %d", got.LevelID, levelID)
	}
	if got.Title != card.Title {
		t.Fatalf("解析标题 = %q，期望 %q", got.Title, card.Title)
	}
}

// TestShareCodeTamper 篡改码→校验失败且不崩溃，错误统一为 ErrBadInput，不泄漏内部信息。
func TestShareCodeTamper(t *testing.T) {
	svc := newShareSvc(t)
	ctx := context.Background()
	card, err := svc.GenerateShareCard(ctx, 42, 3)
	if err != nil {
		t.Fatalf("生成失败: %v", err)
	}
	parts := strings.SplitN(card.Code, ".", 2)
	if len(parts) != 2 || len(parts[1]) < 4 {
		t.Fatalf("分享码形状异常: %q", card.Code)
	}
	// 翻转签名首字符（base64url 字符），必然破坏 HMAC。
	b := []byte(parts[1])
	if b[0] == 'A' {
		b[0] = 'B'
	} else {
		b[0] = 'A'
	}
	tampered := parts[0] + "." + string(b)

	_, err = svc.ResolveShareCard(ctx, 99, tampered)
	if err == nil {
		t.Fatal("篡改签名必须失败")
	}
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("篡改错误应为 ErrBadInput(400)，实际 %v", err)
	}
	// 错误信息不得泄漏 key/签名原文/内部路径。
	if strings.Contains(err.Error(), svc.Cfg().ShareSignKey) || strings.Contains(err.Error(), tampered) {
		t.Fatalf("错误泄漏内部信息: %v", err)
	}
}

// TestShareSignKeyMissing 签名密钥缺失时 fail-loud，不静默用默认弱密钥。
func TestShareSignKeyMissing(t *testing.T) {
	svc := &Service{}
	svc.Cfg().ShareSignKey = "" // 未配置
	ctx := context.Background()

	if _, err := svc.GenerateShareCard(ctx, 42, 1); !errors.Is(err, domain.ErrShareSignKeyMissing) {
		t.Fatalf("生成缺密钥应返回 ErrShareSignKeyMissing，实际 %v", err)
	}
	if _, err := svc.ResolveShareCard(ctx, 42, "anything.sig"); !errors.Is(err, domain.ErrShareSignKeyMissing) {
		t.Fatalf("解析缺密钥应返回 ErrShareSignKeyMissing，实际 %v", err)
	}
}

// TestShareEventsRecordedOnce 生成与解析各记一个确定性事件，恰好一次。
func TestShareEventsRecordedOnce(t *testing.T) {
	svc := newShareSvc(t)
	ctx := context.Background()
	card, err := svc.GenerateShareCard(ctx, 42, 5)
	if err != nil {
		t.Fatalf("生成失败: %v", err)
	}
	if _, err := svc.ResolveShareCard(ctx, 99, card.Code); err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	evs := svc.ShareEvents()
	if len(evs) != 2 {
		t.Fatalf("埋点事件数 = %d，期望 2（生成各一次、解析各一次）: %+v", len(evs), evs)
	}
	if evs[0].Event != domain.ShareEventCreate || evs[0].UserID != 42 {
		t.Fatalf("第一条事件应为 share_code_create/42，实际 %+v", evs[0])
	}
	if evs[1].Event != domain.ShareEventResolve || evs[1].UserID != 99 {
		t.Fatalf("第二条事件应为 share_code_resolve/99，实际 %+v", evs[1])
	}
}

// TestShareEventsBounded 钉住 #449：埋点不能无界累积，固定容量满后只保留最近 N 条。
func TestShareEventsBounded(t *testing.T) {
	svc := newShareSvc(t)
	ctx := context.Background()
	for i := 0; i < shareEventCapacity+10; i++ {
		if _, err := svc.GenerateShareCard(ctx, 42, 1); err != nil {
			t.Fatalf("第 %d 次生成失败: %v", i, err)
		}
	}
	evs := svc.ShareEvents()
	if len(evs) != shareEventCapacity {
		t.Fatalf("埋点应保留最近 %d 条，实际 %d", shareEventCapacity, len(evs))
	}
	for _, ev := range evs {
		if ev.Event != domain.ShareEventCreate || ev.UserID != 42 {
			t.Fatalf("环形缓冲顺序错乱: %+v", ev)
		}
	}
}

// TestShareBusinessDayTimezone 跨天时区：UTC 16:30 = 北京次日，业务日按 Asia/Shanghai 归一。
func TestShareBusinessDayTimezone(t *testing.T) {
	utc1630 := time.Date(2026, 3, 10, 16, 30, 0, 0, time.UTC)
	if got := domain.ShareBusinessDay(utc1630); got != "2026-03-11" {
		t.Fatalf("UTC 16:30 的业务日 = %s，期望 2026-03-11（北京次日）", got)
	}
}

// TestShareCodeStableWithinBusinessDay 同一 (关卡,玩家,业务日) 生成稳定码（幂等可复现）。
func TestShareCodeStableWithinBusinessDay(t *testing.T) {
	svc := newShareSvc(t)
	ctx := context.Background()
	a, err := svc.GenerateShareCard(ctx, 42, 9)
	if err != nil {
		t.Fatal(err)
	}
	b, err := svc.GenerateShareCard(ctx, 42, 9)
	if err != nil {
		t.Fatal(err)
	}
	if a.Code != b.Code {
		t.Fatalf("同一 (关卡,玩家,业务日) 的分享码应稳定：%q vs %q", a.Code, b.Code)
	}
}
