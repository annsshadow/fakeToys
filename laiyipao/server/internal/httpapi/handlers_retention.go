// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package httpapi

import (
	"time"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/domain"
)

// adminRetention 是 GET /admin/retention?from=YYYY-MM-DD&to=YYYY-MM-DD。
//
// 首访 cohort 的 D1/D7 留存；from/to 省略时默认最近 14 天（业务日）。
// 参数解析复用 queryTimeRange：非法日期 / 反转区间是 400，不是静默空结果。
func (s *Server) adminRetention(c fiber.Ctx) error {
	from, to, err := queryTimeRange(c, "from", "to")
	if err != nil {
		return err
	}
	today := domain.TelemetryDay(time.Now())
	if from == nil {
		f := today.AddDate(0, 0, -13)
		from = &f
	}
	if to == nil {
		// 右端开区间：today+1 让今天整天都算进窗口。
		t := today.AddDate(0, 0, 1)
		to = &t
	}
	list, err := s.Svc.AdminRetentionCohorts(c.RequestCtx(), *from, *to)
	if err != nil {
		return err
	}
	return c.JSON(list)
}
