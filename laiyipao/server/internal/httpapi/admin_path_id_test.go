// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// 路径 id 的 32 位语义边界（纯函数，不依赖数据库）。
//
// 为什么单独测：本机是 64 位，`int(id)` 不会自然截断，缺陷在运行时不显形；
// 判据放在「收窄之前是否已拒绝」上，边界值就是 32 位 int 的两个端点。

import (
	"errors"
	"math"
	"strconv"
	"testing"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

func TestParseAdminPathIDBoundaries(t *testing.T) {
	cases := []struct {
		name    string
		raw     string
		want    int
		wantErr bool
	}{
		{"最小合法值 1", "1", 1, false},
		{"32 位 int 上界", strconv.Itoa(math.MaxInt32), math.MaxInt32, false},
		{"上界 +1（32 位装不下）", strconv.Itoa(math.MaxInt32 + 1), 0, true},
		{"int64 上界", strconv.FormatInt(math.MaxInt64, 10), 0, true},
		{"负数", "-1", 0, true},
		{"零", "0", 0, true},
		{"非数字", "abc", 0, true},
		{"空串", "", 0, true},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			got, err := parseAdminPathID(c.raw, "公告")
			if (err != nil) != c.wantErr {
				t.Fatalf("parseAdminPathID(%q) err=%v，期望有错? %v", c.raw, err, c.wantErr)
			}
			if got != c.want {
				t.Fatalf("parseAdminPathID(%q) = %d，期望 %d", c.raw, got, c.want)
			}
			if !c.wantErr {
				return
			}
			var appErr *httperr.Error
			if !errors.As(err, &appErr) {
				t.Fatalf("错误类型 = %T，期望 *httperr.Error（统一错误出口）", err)
			}
			if appErr.Status != fiber.StatusBadRequest || appErr.Code != httperr.CodeBadInput {
				t.Fatalf("状态/码 = %d/%s，期望 400/%s", appErr.Status, appErr.Code, httperr.CodeBadInput)
			}
			if appErr.Message != "公告 ID 非法" {
				t.Fatalf("文案 = %q，期望 %q", appErr.Message, "公告 ID 非法")
			}
		})
	}
}
