// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"errors"
	"fmt"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// ShareEvent 是一次分享埋点（进程内确定性记录，字段与测试对拍）。
type ShareEvent struct {
	Event       string
	UserID      int64
	LevelID     int
	BusinessDay string
}

// ShareCard 是分享卡片数据：关卡摘要（标题/难度/封面占位）+ 可校验分享码。
// 封面用占位符，不承诺任何外部平台（微信等）能力。
type ShareCard struct {
	Code       string `json:"code"`
	LevelID    int    `json:"level_id"`
	Title      string `json:"title"`
	Difficulty int    `json:"difficulty"`
	Cover      string `json:"cover"`
}

const shareCoverPlaceholder = "/assets/level-cover-placeholder.svg"

// GenerateShareCard 为 (分享者, 关卡) 生成分享卡片与签名码。
//
// 业务日按 Asia/Shanghai 归一，同一 (关卡, 分享者, 业务日) 生成稳定码（幂等可复现）。
// 签名密钥来自 config.ShareSignKey（env 注入），缺失时 fail-loud。
func (s *Service) GenerateShareCard(ctx context.Context, userID int64, levelID int) (ShareCard, error) {
	if levelID < 1 || levelID > domain.TotalLevels {
		return ShareCard{}, fmt.Errorf("%w: 关卡 ID 非法", ErrBadInput)
	}
	key := s.Cfg().ShareSignKey
	if key == "" {
		return ShareCard{}, domain.ErrShareSignKeyMissing
	}
	gl, err := s.PlayerLevel(ctx, levelID)
	if err != nil {
		return ShareCard{}, err
	}
	day := domain.ShareBusinessDay(time.Now().In(businessLocation))
	code, err := domain.EncodeShareCode(key, domain.ShareCodePayload{
		LevelID: levelID, UserID: userID, BusinessDay: day,
	})
	if err != nil {
		return ShareCard{}, err
	}
	s.recordShareEvent(ShareEvent{
		Event: domain.ShareEventCreate, UserID: userID, LevelID: levelID, BusinessDay: day,
	})
	return ShareCard{
		Code: code, LevelID: levelID, Title: gl.Name,
		Difficulty: gl.Difficulty, Cover: shareCoverPlaceholder,
	}, nil
}

// ResolveShareCard 校验分享码并返回目标关卡摘要（落地页解析入口）。
//
// 无效/篡改码统一返回 ErrBadInput(400)，不泄漏内部信息、不崩溃。
// userID 是**解析者**（与分享者可能不同），用于埋点区分两端。
func (s *Service) ResolveShareCard(ctx context.Context, userID int64, code string) (ShareCard, error) {
	key := s.Cfg().ShareSignKey
	if key == "" {
		return ShareCard{}, domain.ErrShareSignKeyMissing
	}
	p, err := domain.DecodeShareCode(key, code)
	if err != nil {
		if errors.Is(err, domain.ErrShareSignKeyMissing) {
			return ShareCard{}, err
		}
		return ShareCard{}, fmt.Errorf("%w: %s", ErrBadInput, domain.ErrInvalidShareCode)
	}
	if p.LevelID < 1 || p.LevelID > domain.TotalLevels {
		return ShareCard{}, fmt.Errorf("%w: %s", ErrBadInput, domain.ErrInvalidShareCode)
	}
	// t517：过期判断复用 payload 里已有的 business_day（旧码天然兼容，无需新字段）。
	// 时钟走注入点 nowFunc，边界可证伪；business_day 畸形时 fail-loud 归为无效码。
	expired, err := domain.ShareCodeExpired(p.BusinessDay, nowFunc(), s.Cfg().ShareCodeTTLDays)
	if err != nil {
		return ShareCard{}, fmt.Errorf("%w: %s", ErrBadInput, domain.ErrInvalidShareCode)
	}
	if expired {
		return ShareCard{}, domain.ErrShareCodeExpired
	}
	gl, err := s.PlayerLevel(ctx, p.LevelID)
	if err != nil {
		return ShareCard{}, err
	}
	s.recordShareEvent(ShareEvent{
		Event: domain.ShareEventResolve, UserID: userID, LevelID: p.LevelID, BusinessDay: p.BusinessDay,
	})
	return ShareCard{
		Code: code, LevelID: p.LevelID, Title: gl.Name,
		Difficulty: gl.Difficulty, Cover: shareCoverPlaceholder,
	}, nil
}

// recordShareEvent 记一条进程内埋点（并发安全）。
//
// #449：埋点使用固定容量环形缓冲，避免长驻进程内存随每次分享单调增长。
// 只保留最近 shareEventCapacity 条，旧事件被覆盖。
func (s *Service) recordShareEvent(ev ShareEvent) {
	s.shareEventsMu.Lock()
	if cap(s.shareEvents) < shareEventCapacity {
		s.shareEvents = make([]ShareEvent, shareEventCapacity)
	}
	if s.shareEventsCount < shareEventCapacity {
		s.shareEvents[(s.shareEventsStart+s.shareEventsCount)%shareEventCapacity] = ev
		s.shareEventsCount++
	} else {
		s.shareEvents[s.shareEventsStart] = ev
		s.shareEventsStart++
		if s.shareEventsStart == shareEventCapacity {
			s.shareEventsStart = 0
		}
	}
	s.shareEventsMu.Unlock()
}

// ShareEvents 返回进程内埋点副本（按记录时间顺序，供测试/诊断对拍）。
func (s *Service) ShareEvents() []ShareEvent {
	s.shareEventsMu.Lock()
	defer s.shareEventsMu.Unlock()
	out := make([]ShareEvent, s.shareEventsCount)
	first := shareEventCapacity - s.shareEventsStart
	if first > s.shareEventsCount {
		first = s.shareEventsCount
	}
	copy(out, s.shareEvents[s.shareEventsStart:s.shareEventsStart+first])
	copy(out[first:], s.shareEvents[:s.shareEventsCount-first])
	return out
}
