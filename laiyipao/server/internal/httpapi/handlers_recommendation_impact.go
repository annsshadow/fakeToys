// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// R7 缺口3：推荐落地收益预估的只读入口。
// 参数：kind=skill|equipment, id=配置里的候选 id, replace=当前已装备的 id。
// 重复参数一律 400 —— 模糊输入不该被静默解析成"第一个"。

import (
	"errors"
	"strconv"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/httpapi/httperr"
	"github.com/laiyipao/server/internal/service"
)

func impactSingleQuery(c fiber.Ctx, key string) (string, error) {
	vals := c.RequestCtx().QueryArgs().PeekMulti(key)
	if len(vals) == 0 {
		return "", service.ImpactParamError{Msg: "缺少参数 " + key}
	}
	if len(vals) != 1 {
		return "", service.ImpactParamError{Msg: "参数 " + key + " 不能重复"}
	}
	return string(vals[0]), nil
}

func (s *Server) meRecommendationImpact(c fiber.Ctx) error {
	kind, err := impactSingleQuery(c, "kind")
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, err.Error())
	}
	idRaw, err := impactSingleQuery(c, "id")
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, err.Error())
	}
	replaceRaw, err := impactSingleQuery(c, "replace")
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, err.Error())
	}
	candidateID, err := strconv.Atoi(idRaw)
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "id 必须是整数")
	}
	replacedID, err := strconv.Atoi(replaceRaw)
	if err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "replace 必须是整数")
	}
	resp, err := s.Svc.RecommendationImpact(c.RequestCtx(), userIDFrom(c), kind, candidateID, replacedID)
	if err != nil {
		var pe service.ImpactParamError
		if errors.As(err, &pe) {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, pe.Error())
		}
		return err
	}
	return c.JSON(service.NormalizeNilSlices(resp))
}
