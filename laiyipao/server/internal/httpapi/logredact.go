// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"regexp"
	"strings"
)

// redactForLog 把一段 URL 收敛为可安全落日志的形态。
//
// 背景：仓库对「昵称/令牌不得进日志」有明确口径，httperr.Render 已只打
// c.Path()（见 httperr/error_entry_test.go 的 TestErrorLogDoesNotLeakQueryValues），
// 但访问日志与 panic 日志此前用 c.OriginalURL()，查询串里的
// `?keyword=<昵称/手机号/邮箱>` 会原样落盘 —— 两个出口口径不一致，且后者没有守卫。
// 此函数统一收敛：
//  1. 丢弃 query/fragment（连 URL 编码形态一并消失，比逐值掩码更彻底，
//     且无需维护「哪些参数名敏感」的名单）；
//  2. 对残留 path 里的手机号/邮箱做掩码（路径参数偶尔携带 PII）。
//
// 注意：只接收 URL 字符串，不查库、不发请求，纯逻辑，便于单测钉死口径。
func redactForLog(raw string) string {
	path := raw
	if i := strings.IndexAny(path, "?#"); i >= 0 {
		path = path[:i]
	}
	return maskPII(path)
}

var (
	// 11 位中国大陆手机号（1[3-9] 开头）。
	phoneRE = regexp.MustCompile(`1[3-9][0-9]{9}`)
	// 通用邮箱形态。
	emailRE = regexp.MustCompile(`[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}`)
)

// maskPII 掩码手机号（保留前 3 后 4）与邮箱（保留域名，便于诊断是哪个域）。
// 先处理邮箱再处理手机号：避免手机号形态的邮箱本地部分被两段规则切开。
func maskPII(s string) string {
	s = emailRE.ReplaceAllStringFunc(s, func(m string) string {
		if at := strings.IndexByte(m, '@'); at >= 0 {
			return "***" + m[at:]
		}
		return "***"
	})
	s = phoneRE.ReplaceAllStringFunc(s, func(m string) string {
		if len(m) <= 7 {
			return "***"
		}
		return m[:3] + "****" + m[len(m)-4:]
	})
	return s
}
