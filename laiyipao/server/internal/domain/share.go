// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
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
