// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package config

import (
	"testing"

	"github.com/laiyipao/server/internal/domain"
)

// TestShareCodeTTLDefaultMatchesDomain 钉住 config 默认 TTL 与 domain 常量一致（t517）。
// 两处各写 30 容易在改动时漂移：config 默认变了而 domain 文档没跟上，
// 或反之。这条测试让任何一处单独改动都红。
func TestShareCodeTTLDefaultMatchesDomain(t *testing.T) {
	t.Setenv("SHARE_CODE_TTL_DAYS", "")
	cfg := Load()
	if cfg.ShareCodeTTLDays != domain.ShareCodeTTLDefaultDays {
		t.Fatalf("ShareCodeTTLDays 默认 = %d，domain 常量 = %d；两处必须一致",
			cfg.ShareCodeTTLDays, domain.ShareCodeTTLDefaultDays)
	}
}

// TestShareCodeTTLEnvOverride env 可覆盖 TTL（集中定义、可配置）。
func TestShareCodeTTLEnvOverride(t *testing.T) {
	t.Setenv("SHARE_CODE_TTL_DAYS", "7")
	if got := Load().ShareCodeTTLDays; got != 7 {
		t.Fatalf("SHARE_CODE_TTL_DAYS=7 应读到 7，实际 %d", got)
	}
}
