// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package httpapi

import (
	"errors"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
	"github.com/laiyipao/server/internal/service"
)

// telemetryEventsPost 是 C13 埋点批量上报端点。
// 挂在 requireUser 分组下：user_id 只从令牌取，客户端无法冒填他人身份。
// authRateLimit 按用户限流；容量上限在 service.IngestEvents 再校验一次。
func (s *Server) telemetryEventsPost(c fiber.Ctx) error {
	var body struct {
		Events []service.IncomingTelemetryEvent `json:"events"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if len(body.Events) == 0 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "events 不能为空")
	}
	inserted, err := s.Svc.IngestEvents(c.RequestCtx(), userIDFrom(c), body.Events)
	if err != nil {
		if errors.Is(err, service.ErrBadInput) {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, err.Error())
		}
		return httperr.New(fiber.StatusInternalServerError, httperr.CodeInternalError, "埋点上报失败")
	}
	return c.Status(fiber.StatusAccepted).JSON(fiber.Map{"accepted": inserted})
}
