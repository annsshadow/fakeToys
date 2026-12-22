// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// t68：商城批量重排必须原子。
//
// 后台此前的「上移/下移」是两次独立的 PUT /admin/shop/:id：
// 第一次成功、第二次失败时两件商品会拿到相同的 sort_order，
// 顺序错乱且没有任何回执说明只生效了一半。

import (
	"context"
	"encoding/json"
	"errors"
	"sort"
	"strconv"
	"sync"
	"testing"
	"time"
)

// shopCategoryWithItems 取一个种子商城里有足够多商品的分类。
func shopCategoryWithItems(t *testing.T, ts *testService, min int) (string, []int64) {
	t.Helper()
	var category string
	if err := ts.pool.QueryRow(context.Background(),
		`SELECT category FROM shop_items GROUP BY category HAVING COUNT(*) >= $1 ORDER BY category LIMIT 1`,
		min).Scan(&category); err != nil {
		t.Fatalf("种子商城缺少至少 %d 件同类商品：%v", min, err)
	}
	return category, shopIDsInOrder(t, ts, category)
}

// shopIDsInOrder 按玩家/后台看到的顺序（sort_order, id）返回某分类的 id。
func shopIDsInOrder(t *testing.T, ts *testService, category string) []int64 {
	t.Helper()
	rows, err := ts.pool.Query(context.Background(),
		`SELECT id FROM shop_items WHERE category = $1 ORDER BY sort_order, id`, category)
	if err != nil {
		t.Fatalf("读商城分类 %s 失败：%v", category, err)
	}
	defer rows.Close()
	var ids []int64
	for rows.Next() {
		var id int64
		if err := rows.Scan(&id); err != nil {
			t.Fatalf("扫描商品 id 失败：%v", err)
		}
		ids = append(ids, id)
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("遍历商品失败：%v", err)
	}
	return ids
}

// shopSortSnapshot 是全表 id→sort_order 的稳定快照（判定零副作用用）。
func shopSortSnapshot(t *testing.T, ts *testService) string {
	t.Helper()
	rows, err := ts.pool.Query(context.Background(), `SELECT id, sort_order FROM shop_items ORDER BY id`)
	if err != nil {
		t.Fatalf("读 sort_order 快照失败：%v", err)
	}
	defer rows.Close()
	out := ""
	for rows.Next() {
		var id int64
		var so int
		if err := rows.Scan(&id, &so); err != nil {
			t.Fatalf("扫描 sort_order 失败：%v", err)
		}
		out += strconv.FormatInt(id, 10) + "=" + strconv.Itoa(so) + ";"
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("遍历 sort_order 失败：%v", err)
	}
	return out
}

func reverseIDs(ids []int64) []int64 {
	out := make([]int64, len(ids))
	for i := range ids {
		out[i] = ids[len(ids)-1-i]
	}
	return out
}

func TestAdminReorderShopItemsPermutesSortOrder(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID, _, _ := ts.newAdminFixture(t, "reorder", 1)
	category, orig := shopCategoryWithItems(t, ts, 3)

	// 原 sort_order 值（升序）：重排后第 i 个 id 应拿到第 i 小的旧值。
	byID := map[int64]int{}
	var origVals []int
	rows, err := ts.pool.Query(ctx, `SELECT id, sort_order FROM shop_items WHERE category = $1`, category)
	if err != nil {
		t.Fatalf("读分类 %s 的 sort_order 失败：%v", category, err)
	}
	for rows.Next() {
		var id int64
		var so int
		if err := rows.Scan(&id, &so); err != nil {
			rows.Close()
			t.Fatalf("扫描 sort_order 失败：%v", err)
		}
		byID[id] = so
		origVals = append(origVals, so)
	}
	rows.Close()
	if err := rows.Err(); err != nil {
		t.Fatalf("遍历 sort_order 失败：%v", err)
	}
	sort.Ints(origVals)
	reversed := reverseIDs(orig)

	resp, err := ts.AdminReorderShopItems(ctx, reversed, AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"})
	if err != nil {
		t.Fatalf("重排失败：%v", err)
	}
	if resp.Category != category {
		t.Errorf("响应分类 = %q，期望 %q", resp.Category, category)
	}
	if len(resp.IDs) != len(reversed) || len(resp.SortOrders) != len(reversed) {
		t.Fatalf("响应长度 = %d/%d，期望 %d", len(resp.IDs), len(resp.SortOrders), len(reversed))
	}
	for i := range reversed {
		if resp.IDs[i] != reversed[i] {
			t.Errorf("响应 ids[%d] = %d，期望 %d", i, resp.IDs[i], reversed[i])
		}
		if resp.SortOrders[i] != origVals[i] {
			t.Errorf("响应 sort_orders[%d] = %d，期望 %d", i, resp.SortOrders[i], origVals[i])
		}
	}

	// 落库：旧值互不相同时新顺序就是 reversed。
	unique := true
	for i := 1; i < len(origVals); i++ {
		if origVals[i] == origVals[i-1] {
			unique = false
		}
	}
	if unique {
		got := shopIDsInOrder(t, ts, category)
		if len(got) != len(reversed) {
			t.Fatalf("落库条数 = %d，期望 %d", len(got), len(reversed))
		}
		for i := range reversed {
			if got[i] != reversed[i] {
				t.Fatalf("落库顺序 = %v，期望 %v", got, reversed)
			}
		}
	}

	// 全局 sort_order 多重集不变：其它分类的全局位置不能被顺手改掉。
	all := []int{}
	rowsAll, err := ts.pool.Query(ctx, `SELECT sort_order FROM shop_items`)
	if err != nil {
		t.Fatalf("读全局 sort_order 失败：%v", err)
	}
	for rowsAll.Next() {
		var so int
		if err := rowsAll.Scan(&so); err != nil {
			rowsAll.Close()
			t.Fatalf("扫描全局 sort_order 失败：%v", err)
		}
		all = append(all, so)
	}
	rowsAll.Close()
	sort.Ints(all)
	for i := 1; i < len(all); i++ {
		if all[i] == all[i-1] && unique {
			t.Errorf("重排后出现重复 sort_order %d（原值互不相同）", all[i])
		}
	}

	// 审计：一行 reorder_shop_items，before/after 能对账。
	var detail []byte
	if err := ts.pool.QueryRow(ctx,
		`SELECT detail FROM admin_audit_logs WHERE action = 'reorder_shop_items' ORDER BY id DESC LIMIT 1`).Scan(&detail); err != nil {
		t.Fatalf("没有重排审计行：%v", err)
	}
	var parsed struct {
		Before map[string]int `json:"before"`
		After  map[string]int `json:"after"`
	}
	if err := json.Unmarshal(detail, &parsed); err != nil {
		t.Fatalf("审计 detail 不是合法 JSON：%v", err)
	}
	for i, id := range reversed {
		key := strconv.FormatInt(id, 10)
		if parsed.Before[key] != byID[id] {
			t.Errorf("审计 before[%s] = %d，期望 %d", key, parsed.Before[key], byID[id])
		}
		if parsed.After[key] != origVals[i] {
			t.Errorf("审计 after[%s] = %d，期望 %d", key, parsed.After[key], origVals[i])
		}
	}
}

func TestAdminReorderShopItemsRejectsInvalidInputWithoutSideEffects(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID, _, _ := ts.newAdminFixture(t, "reorderbad", 1)
	audit := AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"}
	_, ids := shopCategoryWithItems(t, ts, 2)
	// 跨分类用例要一个真正不同的分类。
	var foreignID int64
	if err := ts.pool.QueryRow(ctx,
		`SELECT id FROM shop_items WHERE category <> (SELECT category FROM shop_items WHERE id = $1) ORDER BY id LIMIT 1`,
		ids[0]).Scan(&foreignID); err != nil {
		t.Fatalf("种子商城缺少第二个分类：%v", err)
	}

	base := shopSortSnapshot(t, ts)
	cases := []struct {
		name string
		ids  []int64
		want error
	}{
		{"空列表", nil, ErrBadInput},
		{"重复 id", []int64{ids[0], ids[0]}, ErrBadInput},
		{"非正 id", []int64{ids[0], 0}, ErrBadInput},
		{"跨分类", []int64{ids[0], foreignID}, ErrBadInput},
		{"不存在", []int64{ids[0], 99999999}, ErrNotFound},
	}
	for _, c := range cases {
		if _, err := ts.AdminReorderShopItems(ctx, c.ids, audit); !errors.Is(err, c.want) {
			t.Errorf("%s：应 %v，实际 %v", c.name, c.want, err)
		}
		if now := shopSortSnapshot(t, ts); now != base {
			t.Fatalf("%s：失败后 sort_order 被改动\n前：%s\n后：%s", c.name, base, now)
		}
	}
}

func TestAdminReorderShopItemsAuditFailureRollsBack(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID, _, _ := ts.newAdminFixture(t, "reorderaudit", 1)
	_, ids := shopCategoryWithItems(t, ts, 2)
	base := shopSortSnapshot(t, ts)

	// 让审计写入必然失败：重命名审计表。库是一次性的，无需恢复数据；
	// 但 newAdminFixture 的清理要删审计行，所以退出前必须把表名还原（LIFO）。
	if _, err := ts.pool.Exec(ctx, `ALTER TABLE admin_audit_logs RENAME TO admin_audit_logs_t68`); err != nil {
		t.Fatalf("重命名审计表失败：%v", err)
	}
	t.Cleanup(func() {
		_, _ = ts.pool.Exec(context.Background(), `ALTER TABLE admin_audit_logs_t68 RENAME TO admin_audit_logs`)
	})

	if _, err := ts.AdminReorderShopItems(ctx, reverseIDs(ids), AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"}); err == nil {
		t.Fatal("审计写失败时重排应整体回滚并报错")
	}
	if now := shopSortSnapshot(t, ts); now != base {
		t.Errorf("审计失败后 sort_order 仍被改动\n前：%s\n后：%s", base, now)
	}
}

// TestAdminReorderShopItemsEmptyCategoryIsNotASentinel 钉住空串分类的边界（t82 / t69 低危③）。
//
// category 列是 NOT NULL 但没有 CHECK，空串是**合法数据值**。旧实现拿 "" 当
// 「还没读到分类」的哨兵，于是 [空分类商品, currency 商品] 这种跨分类请求会绕过
// 同分类校验，把两个分类的 sort_order 混着重排。
func TestAdminReorderShopItemsEmptyCategoryIsNotASentinel(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID, _, _ := ts.newAdminFixture(t, "reorderempty", 1)
	audit := AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"}
	_, ids := shopCategoryWithItems(t, ts, 2)
	emptyID, otherID := ids[0], ids[1]

	if _, err := ts.pool.Exec(ctx, `UPDATE shop_items SET category = '' WHERE id = $1`, emptyID); err != nil {
		t.Fatalf("制造空分类行失败：%v", err)
	}
	base := shopSortSnapshot(t, ts)
	// 空串排在前面：旧实现会在第二件商品上把 "" 当成「未设置」，直接改写成 currency。
	if _, err := ts.AdminReorderShopItems(ctx, []int64{emptyID, otherID}, audit); !errors.Is(err, ErrBadInput) {
		t.Errorf("空分类 + 正常分类应 ErrBadInput，实际 %v", err)
	}
	if now := shopSortSnapshot(t, ts); now != base {
		t.Fatalf("跨分类失败后 sort_order 被改动\n前：%s\n后：%s", base, now)
	}

	// 同一空分类组内重排仍然允许，响应原样回显 ""（空串是值，不是哨兵）。
	if _, err := ts.pool.Exec(ctx, `UPDATE shop_items SET category = '' WHERE id = $1`, otherID); err != nil {
		t.Fatalf("制造第二个空分类行失败：%v", err)
	}
	resp, err := ts.AdminReorderShopItems(ctx, []int64{otherID, emptyID}, audit)
	if err != nil {
		t.Fatalf("同一空分类组内重排应成功：%v", err)
	}
	if resp.Category != "" {
		t.Errorf("响应分类 = %q，期望原样回显空串", resp.Category)
	}
}

// TestAdminReorderShopItemsConcurrentPermutations 钉住并发重排（t82 / t69 低危②）。
//
// 两个请求同时重排同一组商品：固定锁序让它们排队而不是互锁；后提交者读到的是
// 前一个请求写完的值，因此最终 id→sort_order 必须恰好等于某个请求的完整排列，
// 值多重集不变（无重复、无丢失），且两个请求都不能报错（死锁会立刻报错）。
func TestAdminReorderShopItemsConcurrentPermutations(t *testing.T) {
	ts := openScratchService(t)
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()
	adminID, _, _ := ts.newAdminFixture(t, "reorderconc", 1)
	audit := AdminAuditCtx{AdminID: adminID, IP: "127.0.0.1"}
	category, ids := shopCategoryWithItems(t, ts, 3)

	vals := make([]int, 0, len(ids))
	rows, err := ts.pool.Query(ctx, `SELECT sort_order FROM shop_items WHERE category = $1`, category)
	if err != nil {
		t.Fatalf("读 sort_order 失败：%v", err)
	}
	for rows.Next() {
		var so int
		if err := rows.Scan(&so); err != nil {
			rows.Close()
			t.Fatalf("扫描 sort_order 失败：%v", err)
		}
		vals = append(vals, so)
	}
	rows.Close()
	if err := rows.Err(); err != nil {
		t.Fatalf("遍历 sort_order 失败：%v", err)
	}
	sort.Ints(vals)

	mapping := func(perm []int64) map[int64]int {
		m := make(map[int64]int, len(perm))
		for i, id := range perm {
			m[id] = vals[i]
		}
		return m
	}
	perms := [][]int64{append([]int64(nil), ids...), reverseIDs(ids)}
	want := []map[int64]int{mapping(perms[0]), mapping(perms[1])}

	equalMap := func(a, b map[int64]int) bool {
		if len(a) != len(b) {
			return false
		}
		for k, v := range a {
			if b[k] != v {
				return false
			}
		}
		return true
	}

	const rounds = 8
	for r := 0; r < rounds; r++ {
		errs := make([]error, len(perms))
		start := make(chan struct{})
		var wg sync.WaitGroup
		for i := range perms {
			wg.Add(1)
			go func(i int) {
				defer wg.Done()
				<-start
				_, errs[i] = ts.AdminReorderShopItems(ctx, perms[i], audit)
			}(i)
		}
		close(start)
		wg.Wait()
		for i, err := range errs {
			if err != nil {
				t.Fatalf("第 %d 轮请求 %d 失败（死锁或锁等待超时？）：%v", r, i, err)
			}
		}

		got := make(map[int64]int, len(ids))
		rows, err := ts.pool.Query(ctx, `SELECT id, sort_order FROM shop_items WHERE id = ANY($1)`, ids)
		if err != nil {
			t.Fatalf("第 %d 轮读回 sort_order 失败：%v", r, err)
		}
		gotVals := make([]int, 0, len(ids))
		for rows.Next() {
			var id int64
			var so int
			if err := rows.Scan(&id, &so); err != nil {
				rows.Close()
				t.Fatalf("扫描回读值失败：%v", err)
			}
			got[id] = so
			gotVals = append(gotVals, so)
		}
		rows.Close()
		if err := rows.Err(); err != nil {
			t.Fatalf("遍历回读值失败：%v", err)
		}
		sort.Ints(gotVals)
		if len(gotVals) != len(vals) {
			t.Fatalf("第 %d 轮回读条数 = %d，期望 %d", r, len(gotVals), len(vals))
		}
		for i := range vals {
			if gotVals[i] != vals[i] {
				t.Fatalf("第 %d 轮 sort_order 多重集被破坏：%v，期望 %v", r, gotVals, vals)
			}
		}
		if !equalMap(got, want[0]) && !equalMap(got, want[1]) {
			t.Fatalf("第 %d 轮最终排列既不是请求 A 也不是请求 B：%v", r, got)
		}
	}
}
