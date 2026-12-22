// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// t68：批量重排端点的路由优先级、写权限与契约。
//
// 业务原子性在 service 包单测里（含审计失败回滚）；这里只覆盖 e2e 才能
// 证明的三件事：
//   - /shop/reorder 不被 /shop/:id 先吞掉（否则 "reorder" 会被当成 id）；
//   - readonly 角色被 requireWritable 挡住；
//   - 成功响应的 JSON 形状与审计行真的落库。

import (
	"bytes"
	"context"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"
)

func TestE2EAdminShopReorder(t *testing.T) {
	e2eScratchDB(t)
	e := newE2E(t)
	ctx := context.Background()
	_, adminTok := e.newAdmin(t, "shopreorder")
	_, readonlyTok := e.newAdminRole(t, "shopreorderro", "readonly")

	// 同一分类、sort_order 不同的两件商品：交换后顺序可判定。
	var idA, idB int64
	var sortA, sortB int
	if err := e.pool.QueryRow(ctx, `
		SELECT a.id, b.id, a.sort_order, b.sort_order
		FROM shop_items a JOIN shop_items b
		  ON b.category = a.category AND b.id > a.id AND b.sort_order > a.sort_order
		ORDER BY a.id, b.id LIMIT 1`).Scan(&idA, &idB, &sortA, &sortB); err != nil {
		t.Fatalf("种子商城缺少可重排的两件同类商品：%v", err)
	}

	// 0) 坏 JSON：handler 的解析分支必须 400（同一个 e2e 库，不依赖共享库）。
	badReq := rawJSONRequest("PUT", "/api/v1/admin/shop/reorder", "{invalid-json")
	badReq.Header.Set("Authorization", "Bearer "+adminTok)
	badResp, err := e.app.Test(badReq, fiber.TestConfig{Timeout: 5 * time.Second})
	if err != nil {
		t.Fatalf("坏 JSON 请求失败：%v", err)
	}
	badResp.Body.Close()
	if badResp.StatusCode != fiber.StatusBadRequest {
		t.Errorf("坏 JSON 应 400，实际 %d", badResp.StatusCode)
	}
	// 1) 路由优先级：不存在的 id 应得到 service 的 404 not_found，
	//    而不是被 /:id 解析成「商品 ID 非法」的 400。
	status, body := e.put(t, "/api/v1/admin/shop/reorder", adminTok, map[string]any{"ids": []int64{99999999}})
	if status != fiber.StatusNotFound {
		t.Fatalf("未知 id 应 404（证明命中了 reorder 而非 /:id），实际 %d %v", status, body)
	}
	if code := body["error"].(map[string]any)["code"]; code != "not_found" {
		t.Errorf("错误码 = %v，期望 not_found", code)
	}

	// 2) readonly 不能写：requireWritable 的 403 必须先于任何业务逻辑。
	status, body = e.put(t, "/api/v1/admin/shop/reorder", readonlyTok, map[string]any{"ids": []int64{idA, idB}})
	if status != fiber.StatusForbidden {
		t.Fatalf("readonly 重排应 403，实际 %d %v", status, body)
	}
	if code := body["error"].(map[string]any)["code"]; code != "role_not_writable" {
		t.Errorf("错误码 = %v，期望 role_not_writable", code)
	}

	// 3) 成功：反序重排，响应回显分类、新顺序与实际 sort_order。
	status, body = e.put(t, "/api/v1/admin/shop/reorder", adminTok, map[string]any{"ids": []int64{idB, idA}})
	if status != fiber.StatusOK {
		t.Fatalf("重排应 200，实际 %d %v", status, body)
	}
	if body["category"] == nil || body["category"] == "" {
		t.Errorf("响应缺少 category：%v", body)
	}
	ids := body["ids"].([]any)
	if int64(ids[0].(float64)) != idB || int64(ids[1].(float64)) != idA {
		t.Errorf("响应 ids = %v，期望 [%d %d]", ids, idB, idA)
	}
	sortOrders := body["sort_orders"].([]any)
	if int(sortOrders[0].(float64)) != sortA || int(sortOrders[1].(float64)) != sortB {
		t.Errorf("响应 sort_orders = %v，期望 [%d %d]", sortOrders, sortA, sortB)
	}

	// 落库：两行确实交换了 sort_order。
	var gotA, gotB int
	if err := e.pool.QueryRow(ctx, `SELECT
		(SELECT sort_order FROM shop_items WHERE id = $1),
		(SELECT sort_order FROM shop_items WHERE id = $2)`, idA, idB).Scan(&gotA, &gotB); err != nil {
		t.Fatalf("读回 sort_order 失败：%v", err)
	}
	if gotA != sortB || gotB != sortA {
		t.Errorf("落库 sort_order = [%d %d]，期望 [%d %d]", gotA, gotB, sortB, sortA)
	}

	// 后台经济看板（缓存已失效）里该分类的前两件就是新顺序。
	status, econ := e.get(t, "/api/v1/admin/economy", adminTok)
	if status != fiber.StatusOK {
		t.Fatalf("读经济看板失败：%d %v", status, econ)
	}
	var seen int
	for _, raw := range econ["shop"].([]any) {
		row := raw.(map[string]any)
		if row["category"] != body["category"] {
			continue
		}
		want := []int64{idB, idA}[seen]
		if int64(row["id"].(float64)) != want {
			t.Errorf("看板第 %d 件 = %v，期望 %d", seen+1, row["id"], want)
		}
		seen++
		if seen == 2 {
			break
		}
	}
	if seen != 2 {
		t.Errorf("看板里该分类不足两件（seen=%d）", seen)
	}

	// 审计：一行 reorder_shop_items，before/after 能对账。
	var detail []byte
	if err := e.pool.QueryRow(ctx,
		`SELECT detail FROM admin_audit_logs WHERE action = 'reorder_shop_items' ORDER BY id DESC LIMIT 1`).Scan(&detail); err != nil {
		t.Fatalf("没有重排审计行：%v", err)
	}
	if !bytes.Contains(detail, []byte(`"before"`)) || !bytes.Contains(detail, []byte(`"after"`)) {
		t.Errorf("审计 detail 缺少 before/after：%s", detail)
	}
}
