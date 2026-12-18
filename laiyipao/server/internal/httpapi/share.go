// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package httpapi

import (
	"strconv"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

// shareCardGet 生成分享卡片数据（关卡摘要 + 可校验分享码）。
// 挂 requireUser：user_id 只从令牌取，分享者身份不可冒填。
func (s *Server) shareCardGet(c fiber.Ctx) error {
	levelID, err := strconv.Atoi(c.Params("levelID"))
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "关卡 ID 非法")
	}
	card, err := s.Svc.GenerateShareCard(c.RequestCtx(), userIDFrom(c), levelID)
	if err != nil {
		return err
	}
	return c.JSON(card)
}

// shareResolvePost 校验分享码并返回目标关卡摘要（落地页解析入口）。
// 无效/篡改码由 service 返回 ErrBadInput → 400，不泄漏内部信息。
func (s *Server) shareResolvePost(c fiber.Ctx) error {
	var body struct {
		Code string `json:"code"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	card, err := s.Svc.ResolveShareCard(c.RequestCtx(), userIDFrom(c), body.Code)
	if err != nil {
		return err
	}
	return c.JSON(card)
}
