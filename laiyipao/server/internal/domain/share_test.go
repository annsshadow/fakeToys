// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"errors"
	"strings"
	"testing"
)

func TestShareCodeEncodeDecodeRoundTrip(t *testing.T) {
	key := "unit-test-key"
	want := ShareCodePayload{LevelID: 42, UserID: 7, BusinessDay: "2026-12-19"}
	code, err := EncodeShareCode(key, want)
	if err != nil {
		t.Fatalf("编码失败: %v", err)
	}
	if !strings.Contains(code, ".") {
		t.Fatalf("码应为 body.sig 形状: %q", code)
	}
	got, err := DecodeShareCode(key, code)
	if err != nil {
		t.Fatalf("解码失败: %v", err)
	}
	if got != want {
		t.Fatalf("往返 payload = %+v，期望 %+v", got, want)
	}
}

func TestShareCodeDeterministic(t *testing.T) {
	key := "unit-test-key"
	p := ShareCodePayload{LevelID: 1, UserID: 2, BusinessDay: "2026-12-19"}
	a, _ := EncodeShareCode(key, p)
	b, _ := EncodeShareCode(key, p)
	if a != b {
		t.Fatalf("同输入必须同码: %q vs %q", a, b)
	}
	c, _ := EncodeShareCode("another-key", p)
	if a == c {
		t.Fatal("不同密钥不得产出同码")
	}
}

func TestShareCodeMissingKeyFailsLoud(t *testing.T) {
	p := ShareCodePayload{LevelID: 1, UserID: 2, BusinessDay: "2026-12-19"}
	if _, err := EncodeShareCode("", p); !errors.Is(err, ErrShareSignKeyMissing) {
		t.Fatalf("空密钥编码应 fail-loud，实际 %v", err)
	}
	if _, err := DecodeShareCode("", "anything.sig"); !errors.Is(err, ErrShareSignKeyMissing) {
		t.Fatalf("空密钥解码应 fail-loud，实际 %v", err)
	}
}

func TestShareCodeRejectsTamperAndMalformed(t *testing.T) {
	key := "unit-test-key"
	code, _ := EncodeShareCode(key, ShareCodePayload{LevelID: 3, UserID: 4, BusinessDay: "2026-12-19"})
	body, sig, _ := splitShareCode(code)
	flipped := sig
	if strings.HasSuffix(flipped, "A") {
		flipped = flipped[:len(flipped)-1] + "B"
	} else {
		flipped = flipped[:len(flipped)-1] + "A"
	}
	cases := map[string]string{
		"篡改签名":    body + "." + flipped,
		"篡改载荷":    "eyJmb28iOjF9." + sig,
		"无分隔符":    "no-dot-here",
		"多分隔符":    body + "." + sig + ".extra",
		"空载荷":     "." + sig,
		"空签名":     body + ".",
		"坏base64": body + ".!!!not-base64!!!",
	}
	for name, bad := range cases {
		t.Run(name, func(t *testing.T) {
			if _, err := DecodeShareCode(key, bad); !errors.Is(err, ErrInvalidShareCode) {
				t.Fatalf("应拒绝并归一为 ErrInvalidShareCode，实际 %v", err)
			}
		})
	}
}
