// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"strconv"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
	"github.com/laiyipao/server/internal/service"
)

// R21 玩家卡点教练端点：只接受 window_days=30（缺省 30），user_id 来自会话。
func (s *Server) meLevelCoach(c fiber.Ctx) error {
	vals := c.RequestCtx().QueryArgs().PeekMulti("window_days")
	if len(vals) > 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "参数 window_days 不能重复")
	}
	window := strconv.Itoa(service.LevelCoachWindowDaysValue)
	if len(vals) == 1 && string(vals[0]) != window {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "window_days 只接受 "+window)
	}
	res, err := s.Svc.MeLevelCoach(c.RequestCtx(), userIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(res)
}
