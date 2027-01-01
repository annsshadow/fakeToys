// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"strconv"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
	"github.com/laiyipao/server/internal/service"
)

func (s *Server) listMails(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	page, err := s.Svc.ListMailsPage(c.RequestCtx(), userIDFrom(c), limit, c.Query("cursor"))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{
		"items":           page.Items,
		"next_cursor":     page.NextCursor,
		"has_more":        page.HasMore,
		"total":           page.Total,
		"unclaimed_count": page.Unclaimed,
	}))
}

func (s *Server) claimMail(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id <= 0 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "mail id 必须是正整数")
	}
	reward, err := s.Svc.ClaimMail(c.RequestCtx(), service.ClaimMailInput{MailboxID: id, UserID: userIDFrom(c)})
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(fiber.Map{"reward": reward}))
}
