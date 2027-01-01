// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
)

func TestT4ShopListMarksOwnedUniqueEquipment(t *testing.T) {
	// #674: 已拥有唯一装备在商城列表中应标记 owned，且不可再次购买。
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	ts.exec(t, `INSERT INTO equipment (id, code, name, slot, tier, element, descr, base_armor, base_bonus_pct, unlock_level) VALUES (1,'sword_wood','木剑','weapon',1,'neutral','测试装备',0,5,1) ON CONFLICT (id) DO NOTHING`)
	ts.exec(t, `INSERT INTO user_equipment (user_id, equipment_id, slot, equipped) VALUES ($1,1,'weapon',false) ON CONFLICT DO NOTHING`, uid)
	ts.exec(t, `INSERT INTO shop_items (id,code,name,category,price,payload,limit_per_day,sort_order,enabled) VALUES (91001,'t4_eq1','木剑','equipment','{"coin":100}','{"equipment_1":1}',1,900,true) ON CONFLICT (id) DO NOTHING`)

	items, err := ts.LoadShop(ctx, uid)
	if err != nil {
		t.Fatalf("LoadShop: %v", err)
	}
	var got *ShopItemView
	for i := range items {
		if items[i].Code == "t4_eq1" {
			got = &items[i]
			break
		}
	}
	if got == nil {
		t.Fatalf("shop item t4_eq1 not found")
	}
	if !got.Owned {
		t.Fatalf("已拥有唯一装备应标记 owned=true, got %+v", got)
	}

	_, err = ts.Buy(ctx, uid, int64(got.ID))
	if err == nil {
		t.Fatalf("已拥有唯一装备重复购买应拒绝")
	}
}

func TestT4AdminShopPayloadAllowsGemInstanceButPriceRejectsIt(t *testing.T) {
	// #675: payload 允许 gem_instance（种子/发货支持），price 必须拒绝不可扣减的 gem_instance。
	ts := openScratchService(t)
	ctx := context.Background()
	var id int64
	if err := ts.pool.QueryRow(ctx, `INSERT INTO shop_items (id,code,name,category,price,payload,limit_per_day,sort_order,enabled) VALUES (91002,'t4_gem','宝石','gem','{"coin":100}','{"coin":1}',0,901,true) RETURNING id`).Scan(&id); err != nil {
		t.Fatalf("insert: %v", err)
	}
	if _, err := ts.AdminUpdateShopItem(ctx, id, map[string]any{"payload": map[string]any{"gem_instance": 1}}); err != nil {
		t.Fatalf("payload gem_instance should be allowed: %v", err)
	}
	_, err := ts.AdminUpdateShopItem(ctx, id, map[string]any{"price": map[string]any{"gem_instance": 1}})
	if err == nil {
		t.Fatalf("price gem_instance must be rejected")
	}
}

func TestT4AdminShopRejectsEmptyOrZeroPayloadForPricedItem(t *testing.T) {
	// #676: 付费商品的 payload 不能为空/全零，否则会扣款但不发货。
	ts := openScratchService(t)
	ctx := context.Background()
	var id int64
	if err := ts.pool.QueryRow(ctx, `INSERT INTO shop_items (id,code,name,category,price,payload,limit_per_day,sort_order,enabled) VALUES (91003,'t4_empty','空包','misc','{"coin":100}','{"coin":1}',1,902,true) RETURNING id`).Scan(&id); err != nil {
		t.Fatalf("insert: %v", err)
	}
	for _, payload := range []any{map[string]any{}, map[string]any{"coin": 0}} {
		_, err := ts.AdminUpdateShopItem(ctx, id, map[string]any{"payload": payload})
		if err == nil {
			t.Fatalf("empty/zero payload must be rejected for priced item, payload=%v", payload)
		}
	}
	if _, err := ts.AdminUpdateShopItem(ctx, id, map[string]any{"payload": map[string]any{"coin": 10}}); err != nil {
		t.Fatalf("valid payload should be accepted: %v", err)
	}
}
