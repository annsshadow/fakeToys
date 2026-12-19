// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"
)

// 分享码是**服务端确定性数据**，不是微信能力、不带任何分享奖励：
// 仅编码「关卡 + 分享者 + 业务日」，用 env 注入的密钥做 HMAC 签名，
// 让落地页能校验来源并跳到对应关卡。密钥缺失一律 fail-loud。

// ErrShareSignKeyMissing 表示分享签名密钥未配置：绝不静默回退到弱默认密钥。
var ErrShareSignKeyMissing = errors.New("分享签名密钥未配置")

// ErrInvalidShareCode 表示分享码格式错/签名不符/已损坏。
// 统一文案，不回报究竟是哪一步失败，避免给攻击者区分「格式错」与「签名错」的预言机。
var ErrInvalidShareCode = errors.New("分享码无效")

// ErrShareCodeExpired 表示分享码已过有效期（t517）。
//
// 与 ErrInvalidShareCode 区分开：码本身合法（签名相符、格式正确），只是
// 生成日距今超过 TTL。客户端据此给用户「链接已过期」的可读提示，而非
// 「无效分享码」——两者对用户是完全不同的处置（过期可让分享者重新生成）。
var ErrShareCodeExpired = errors.New("分享码已过期")

// ShareCodeTTLDefaultDays 是分享码默认有效期（天），集中定义避免散落魔法数。
// 由 config.ShareCodeTTLDays 从 env 覆盖；<=0 表示关闭过期（兼容旧码/测试）。
const ShareCodeTTLDefaultDays = 30

// 分享埋点事件名（share_ 前缀，确定性、可证伪）。
const (
	ShareEventCreate  = "share_code_create"
	ShareEventResolve = "share_code_resolve"
)

// ShareCodePayload 是分享码里携带的**最小确定性数据**。
//
// 不含昵称/设备/位置等隐私字段（借鉴 TelemetryAllowedProps 的裁剪纪律），
// user_id 是分享者自增 id（与 telemetry token_id 同类，非凭证）。
type ShareCodePayload struct {
	LevelID     int    `json:"level_id"`
	UserID      int64  `json:"user_id"`
	BusinessDay string `json:"business_day"`
}

// ShareBusinessDay 把时刻归一到 Asia/Shanghai 业务日（YYYY-MM-DD）。
// 复用 TelemetryDay 的唯一日界来源，保证跨天时区与留存/签到同口径；
// 同一 (关卡,玩家,业务日) 因此生成稳定码（幂等可复现）。
func ShareBusinessDay(now time.Time) string {
	return TelemetryDay(now).Format("2006-01-02")
}

// ShareCodeExpired 判断业务日 businessDay 生成的分享码在 now 时刻是否已过期（t517）。
//
// 之所以复用 business_day 而不是新增时间戳字段：分享码的 payload 早已带
// 「生成业务日」（ShareBusinessDay，Asia/Shanghai 归一），它本身就是时间戳语义；
// 复用它意味着**旧码天然兼容**（历史码都有 business_day），无需迁移、无需新字段、不破坏签名。
//
// 口径：
//   - ttlDays <= 0 表示关闭过期（返回 false），供测试与「旧码不判过期」的兼容档；
//   - businessDay 无法按 YYYY-MM-DD 解析 → 返回 error（畸形码，调用方按无效码处理，fail-loud）；
//   - 以 now 的 Asia/Shanghai 业务日为基准，天数差 >= ttlDays 视为过期（满 30 天即过期）。
//
// 纯函数：时钟由入参 now 注入，边界完全可证伪，不依赖真实时间。
func ShareCodeExpired(businessDay string, now time.Time, ttlDays int) (bool, error) {
	if ttlDays <= 0 {
		return false, nil
	}
	generated, err := time.ParseInLocation("2006-01-02", businessDay, telemetryLocation)
	if err != nil {
		return false, fmt.Errorf("分享码业务日 %q 非法: %w", businessDay, err)
	}
	today := TelemetryDay(now) // 已归一到 Asia/Shanghai 的 00:00
	// 用日历日之差而非 24h 时长：跨时区/夏令时下业务日才是唯一权威口径。
	days := int(today.Sub(generated).Hours() / 24)
	return days >= ttlDays, nil
}

// EncodeShareCode 生成 `base64url(payload).base64url(HMAC-SHA256(key, payload))`。
//
// key 为空直接返回 ErrShareSignKeyMissing（fail-loud），不静默用默认弱密钥。
// payload 的 JSON 由固定结构体序列化，字段顺序确定 → 同输入同码。
func EncodeShareCode(key string, p ShareCodePayload) (string, error) {
	if key == "" {
		return "", ErrShareSignKeyMissing
	}
	raw, err := json.Marshal(p)
	if err != nil {
		return "", err
	}
	body := base64.RawURLEncoding.EncodeToString(raw)
	mac := hmac.New(sha256.New, []byte(key))
	_, _ = mac.Write([]byte(body))
	sig := base64.RawURLEncoding.EncodeToString(mac.Sum(nil))
	return body + "." + sig, nil
}

// DecodeShareCode 校验签名并解析 payload。
//
// 任何失败（密钥缺失、格式错、base64 坏、签名不符、JSON 坏）都返回
// ErrInvalidShareCode（密钥缺失返回 ErrShareSignKeyMissing），不泄漏内部信息。
// hmac.Equal 恒定时间比较，避免计时侧信道。
func DecodeShareCode(key, code string) (ShareCodePayload, error) {
	if key == "" {
		return ShareCodePayload{}, ErrShareSignKeyMissing
	}
	var zero ShareCodePayload
	body, sig, ok := splitShareCode(code)
	if !ok {
		return zero, ErrInvalidShareCode
	}
	got, err := base64.RawURLEncoding.DecodeString(sig)
	if err != nil {
		return zero, ErrInvalidShareCode
	}
	mac := hmac.New(sha256.New, []byte(key))
	_, _ = mac.Write([]byte(body))
	if !hmac.Equal(got, mac.Sum(nil)) {
		return zero, ErrInvalidShareCode
	}
	raw, err := base64.RawURLEncoding.DecodeString(body)
	if err != nil {
		return zero, ErrInvalidShareCode
	}
	var p ShareCodePayload
	if err := json.Unmarshal(raw, &p); err != nil {
		return zero, ErrInvalidShareCode
	}
	return p, nil
}

// splitShareCode 只接受恰好一段 '.' 分隔、两段都非空的形状。
func splitShareCode(code string) (body, sig string, ok bool) {
	for i := 0; i < len(code); i++ {
		if code[i] == '.' {
			if i == 0 || i == len(code)-1 || strings.ContainsRune(code[i+1:], '.') {
				return "", "", false
			}
			return code[:i], code[i+1:], true
		}
	}
	return "", "", false
}
