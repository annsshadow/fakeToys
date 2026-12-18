// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 玩家战报历史记录的服务层测试（2026-10-30 实质优化第 19 轮）。
//
// 关键行为锚点：
//   - 返回按时间倒序的战斗记录，字段完整（关卡/结果/星级/分数/击杀/漏怪）；
//   - 无记录返回空列表（不是 nil）；
//   - limit 有上界（>50 夹到 50，不是回落到缺省 20）；
//   - 库故障必须报错而不是静默返回空列表。

import (
	"context"
	"fmt"
	"testing"
	"time"
)

func seedBattleFor(t *testing.T, ts *testService, userID int64, levelID int, result string, stars int, createdAt time.Time) int64 {
	t.Helper()
	ctx := context.Background()
	var id int64
	if err := ts.db.Pool.QueryRow(ctx,
		`INSERT INTO battle_records (user_id, level_id, result, stars, score, kills, leaked, replay_hash, created_at)
		 VALUES ($1, $2, $3, $4, 500, 10, 2, $5, $6)
		 RETURNING id`,
		userID, levelID, result, stars, fmt.Sprintf("bh_%d", time.Now().UnixNano()), createdAt).Scan(&id); err != nil {
		t.Fatalf("插入战报失败：%v", err)
	}
	return id
}

func TestMyBattleHistorySucceeds(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	id, _ := newGuestUser(t, ts, "bhist")
	// 两条：先插较旧的输，再插较新的赢 —— 与真实写路径一致（id 随插入递增）。
	// C3 之后排序键是 id，不再假设 created_at 与 id 同序。
	loseID := seedBattleFor(t, ts, id, 2, "lose", 1, time.Now().Add(-2*time.Hour))
	winID := seedBattleFor(t, ts, id, 3, "win", 3, time.Now().Add(-1*time.Hour))

	items, err := ts.MyBattleHistory(ctx, id, 20, 0, "")
	if err != nil {
		t.Fatalf("查询战报历史失败：%v", err)
	}
	if len(items) != 2 {
		t.Fatalf("应有 2 条记录，实际 %d", len(items))
	}
	// 倒序：新的在前
	if items[0].ID != winID {
		t.Errorf("第一条应是最新（win）的战报，实际 id=%d", items[0].ID)
	}
	if items[1].ID != loseID {
		t.Errorf("第二条应是较旧（lose）的战报，实际 id=%d", items[1].ID)
	}
	first := items[0]
	if first.LevelID != 3 || first.Result != "win" || first.Stars != 3 {
		t.Errorf("字段不完整：%+v", first)
	}
	if first.Score != 500 || first.Kills != 10 || first.Leaked != 2 {
		t.Errorf("战斗统计字段不完整：%+v", first)
	}
}

func TestMyBattleHistoryEmpty(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	id, _ := newGuestUser(t, ts, "bhist_empty")
	items, err := ts.MyBattleHistory(ctx, id, 20, 0, "")
	if err != nil {
		t.Fatalf("查询战报历史失败：%v", err)
	}
	if items == nil || len(items) != 0 {
		t.Errorf("无记录应返回空列表（非 nil），实际 %v", items)
	}
}

func TestMyBattleHistoryLimitCap(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	id, _ := newGuestUser(t, ts, "bhist_cap")
	for i := 0; i < 25; i++ {
		seedBattleFor(t, ts, id, i%100+1, "win", 3, time.Now().Add(-time.Duration(i)*time.Minute))
	}

	items, err := ts.MyBattleHistory(ctx, id, 1000, 0, "")
	if err != nil {
		t.Fatalf("查询战报历史失败：%v", err)
	}
	if len(items) != 25 {
		t.Errorf("limit=1000 应夹到上限 50（数据 25 条全返回），实际 %d", len(items))
	}
}

func TestMyBattleHistoryBrokenPool(t *testing.T) {
	ts := openBrokenService(t)
	ctx := context.Background()

	_, err := ts.MyBattleHistory(ctx, 1, 20, 0, "")
	if err == nil {
		t.Fatal("连接池已关闭时查询必须报错，不能静默返回空列表")
	}
}

// TestMyBattleHistoryCursorNoDupUnderInserts 守住 G3（R131 审计）：
// created_at DESC 没有 id tiebreak + OFFSET 翻页，在「翻页途中插入新战报」
// 时会把旧行挤到下一页造成重复/漏行。这里用 keyset 游标走一遍。
func TestMyBattleHistoryCursorNoDupUnderInserts(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	id, _ := newGuestUser(t, ts, "bhist_cursor")
	const n = 14
	// 插入顺序即 created_at 递增顺序（真实写入就是这样：created_at 由 DB now() 填），
	// 末尾 3 条共用同一 created_at —— 跨页边界必须靠 id DESC 才稳定。
	base := time.Now().Add(-30 * time.Second)
	sameTS := base.Add(11 * time.Second)
	baseSet := make(map[int64]bool, n)
	order := make([]int64, 0, n)
	for i := 0; i < n; i++ {
		moment := base.Add(time.Duration(i) * time.Second)
		if i >= 11 {
			moment = sameTS
		}
		bid := seedBattleFor(t, ts, id, i+1, "win", 3, moment)
		baseSet[bid] = true
		order = append(order, bid)
	}

	const limit = 4
	var got []int64
	var cursor int64
	for page := 1; ; page++ {
		p, err := ts.MyBattleHistoryPage(ctx, id, limit, 0, "", cursor)
		if err != nil {
			t.Fatalf("第 %d 页失败：%v", page, err)
		}
		for _, it := range p.Items {
			got = append(got, it.ID)
		}
		if page == 2 {
			// 翻页途中插入一条更新的战报：旧行不该被挤到后续页。
			seedBattleFor(t, ts, id, 99, "win", 3, time.Now())
		}
		if !p.HasMore {
			break
		}
		cursor = p.Items[len(p.Items)-1].ID
	}

	if len(got) != n {
		t.Fatalf("游标翻完收到 %d 行，期望恰好 %d（重复或漏行）", len(got), n)
	}
	seen := map[int64]bool{}
	for _, bid := range got {
		if seen[bid] {
			t.Fatalf("游标翻页出现重复 id=%d", bid)
		}
		seen[bid] = true
		if !baseSet[bid] {
			t.Fatalf("游标翻页混入翻页后插入的 id=%d", bid)
		}
	}

	// 同时间戳的 3 条必须按 id DESC 稳定排序（无 tiebreak 时跨页顺序会漂）。
	var sameOrder []int64
	for _, bid := range got {
		for i := 11; i < n; i++ {
			if order[i] == bid {
				sameOrder = append(sameOrder, bid)
			}
		}
	}
	if len(sameOrder) != 3 || sameOrder[0] < sameOrder[1] || sameOrder[1] < sameOrder[2] {
		t.Fatalf("同时间戳战报未按 id DESC 排序：%v", sameOrder)
	}
}

func TestMyBattleHistoryPagination(t *testing.T) {
	ts := openScratchService(t) // 一次性库，避免共享库数据干扰
	ctx := context.Background()

	id, _ := newGuestUser(t, ts, "bhist_page")
	// 造 5 条战报：i=0 最旧（id 最小），i=4 最新（id 最大）—— 与真实写路径一致。
	// C3 之后排序键就是 id（游标同源），不再假设 created_at 与 id 同序；
	// 旧版本这里按「i=0 最新」造数，恰好依赖了那个不成立的假设。
	ids := make([]int64, 0, 5)
	for i := 0; i < 5; i++ {
		ids = append(ids, seedBattleFor(t, ts, id, i+1, "win", 3, time.Now().Add(-time.Duration(5-i)*time.Minute)))
	}

	// 第一页 2 条：最新的两条（i=4 / i=3，id 倒序）
	page1, err := ts.MyBattleHistory(ctx, id, 2, 0, "")
	if err != nil {
		t.Fatalf("第一页查询失败：%v", err)
	}
	if len(page1) != 2 {
		t.Fatalf("第一页应有 2 条，实际 %d", len(page1))
	}
	if page1[0].ID != ids[4] || page1[1].ID != ids[3] {
		t.Errorf("第一页应按 id 倒序取最新两条，实际 %d/%d", page1[0].ID, page1[1].ID)
	}

	// 第二页 2 条：offset=2
	page2, err := ts.MyBattleHistory(ctx, id, 2, 2, "")
	if err != nil {
		t.Fatalf("第二页查询失败：%v", err)
	}
	if len(page2) != 2 {
		t.Fatalf("第二页应有 2 条，实际 %d", len(page2))
	}
	if page2[0].ID != ids[2] || page2[1].ID != ids[1] {
		t.Errorf("第二页应取第 3/4 新，实际 %d/%d", page2[0].ID, page2[1].ID)
	}

	// 第三页（offset=4）：只剩 1 条（最旧）
	page3, err := ts.MyBattleHistory(ctx, id, 2, 4, "")
	if err != nil {
		t.Fatalf("第三页查询失败：%v", err)
	}
	if len(page3) != 1 || page3[0].ID != ids[0] {
		t.Errorf("第三页应只剩最旧的 1 条，实际 %d", len(page3))
	}

	// 负 offset 夹到 0（不报错）
	neg, err := ts.MyBattleHistory(ctx, id, 2, -1, "")
	if err != nil {
		t.Fatalf("负 offset 查询失败：%v", err)
	}
	if len(neg) != 2 {
		t.Errorf("负 offset 应夹到 0 取第一页，实际 %d", len(neg))
	}
}

// TestMyBattleHistoryResultFilter 守住结果筛选（2026-11-01 新一轮第 80 轮）。
func TestMyBattleHistoryResultFilter(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	id, _ := newGuestUser(t, ts, "bhist_result")
	winID := seedBattleFor(t, ts, id, 1, "win", 3, time.Now().Add(-time.Hour))
	loseID := seedBattleFor(t, ts, id, 2, "lose", 0, time.Now().Add(-time.Hour))

	// result=win：只含胜利
	items, err := ts.MyBattleHistory(ctx, id, 20, 0, "win")
	if err != nil {
		t.Fatalf("result=win 查询失败：%v", err)
	}
	if len(items) != 1 || items[0].ID != winID {
		t.Errorf("result=win 应只含胜利战报，实际 %+v", items)
	}

	// result=lose：只含失败
	items, err = ts.MyBattleHistory(ctx, id, 20, 0, "lose")
	if err != nil {
		t.Fatalf("result=lose 查询失败：%v", err)
	}
	if len(items) != 1 || items[0].ID != loseID {
		t.Errorf("result=lose 应只含失败战报，实际 %+v", items)
	}

	// result 空串：全部
	items, err = ts.MyBattleHistory(ctx, id, 20, 0, "")
	if err != nil {
		t.Fatalf("result 空串查询失败：%v", err)
	}
	if len(items) != 2 {
		t.Errorf("result 空串应返回全部战报，实际 %d", len(items))
	}
}

// TestMyBattleHistoryCursorBoundaryDoesNotSkip 守住 C3（t304 第四轮审计）：
// keyset 游标用的是 id，而**修复前**的排序是 created_at DESC, id DESC ⇒ 两者不同源。
// 现在排序键已改成 id DESC（与游标同源），本用例防的是它被改回时间序。
//
// 注释声称「id 与 created_at 同序」，但长事务里「事务先开始拿 id、后插入」
// 会让更大的 id 配更早的 created_at（created_at 由插入时的 now() 填）。
// 那时 `WHERE id < cursor` 会排除掉 created_at 更晚、id 更小的行，
// 而它又已经不在第一页 ⇒ 两页都拿不到 = 漏行。
func TestMyBattleHistoryCursorBoundaryDoesNotSkip(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid, _ := newGuestUser(t, ts, "bhist_boundary")

	// 手工造出「id 更大、created_at 更早」的错序（长事务的真实形状）：
	//   id=199 → T2（较晚）；id=200 → T1（较早）
	newer := time.Now().Add(-time.Minute)
	older := newer.Add(-time.Minute)
	insert := func(id int64, at time.Time) {
		t.Helper()
		if _, err := ts.db.Pool.Exec(ctx,
			`INSERT INTO battle_records
			   (id, user_id, level_id, result, stars, score, kills, leaked, replay_hash, created_at)
			 VALUES ($1,$2,1,'win',3,500,10,2,$3,$4)`,
			id, uid, fmt.Sprintf("boundary_%d", id), at); err != nil {
			t.Fatalf("插入战报 id=%d 失败：%v", id, err)
		}
	}
	insert(200, older)
	insert(199, newer)

	first, err := ts.MyBattleHistoryPage(ctx, uid, 1, 0, "")
	if err != nil {
		t.Fatalf("第一页失败：%v", err)
	}
	if len(first.Items) != 1 {
		t.Fatalf("第一页应有 1 条，实际 %+v", first.Items)
	}
	second, err := ts.MyBattleHistoryPage(ctx, uid, 1, 0, "", first.Items[0].ID)
	if err != nil {
		t.Fatalf("第二页失败：%v", err)
	}
	if len(second.Items) != 1 {
		t.Fatalf("第二页漏行：游标 id=%d 之后应还有一条（id 与 created_at 错序），实际 %+v",
			first.Items[0].ID, second.Items)
	}
	if second.Items[0].ID == first.Items[0].ID {
		t.Fatalf("同一行跨页重复：%d", second.Items[0].ID)
	}
}
