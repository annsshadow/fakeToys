// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package httpapi

import (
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
		// 统一交给 httperr.Render 分类：ErrBadInput→400、瞬时 DB 故障→503+Retry-After、
		// 其余→500 且真实原因进日志。handler 不再自造文案，避免把可重试的依赖故障
		// 降级成 500、也避免把真实错误原因吞掉（旧写法走 *Error 分支是 logNone）。
		return err
	}
	return c.Status(fiber.StatusAccepted).JSON(fiber.Map{"accepted": inserted})
}
