// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"fmt"
	"strings"
	"testing"
)

// TestAdminUserDetailRecentVerifications_IndexAndSemantics 钉住 00034 与
// AdminUserDetail 第 7 段的查询整形。
//
// # 背景
//
// 「最近验真」原本是一条 OR：
//
//	WHERE verifier_id = $1
//	   OR battle_id IN (SELECT id FROM battle_records WHERE user_id = $1)
//	ORDER BY id DESC LIMIT 10
//
// replay_verifications 没有 verifier_id 打头的索引，OR 又让已有的
// battle_id 索引用不上，只能倒扫主键再逐行过滤。00034 建了
// (verifier_id, id DESC)，查询侧拆成两路 TOP 10 再 UNION。
//
// # 判据（两条都不能少）
//
//  1. 计划：新查询的「我发起的」分支必须出现 Index Cond: verifier_id；
//     ⚠️ 光看「没有 Seq Scan」不够 —— 倒扫主键 + Filter 也不是索引命中。
//  2. 语义：整形后的查询与旧 OR 查询在两路都有命中、且有重叠行时，
//     结果 id 序列必须完全一致（同一行只出一次，顺序、LIMIT 都不变）。
func TestAdminUserDetailRecentVerifications_IndexAndSemantics(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	owner := ts.newUser(t, ctx) // 战报主人（查详情的人）
	mine := ts.newUser(t, ctx)  // 主人自己发起的验真
	other := ts.newUser(t, ctx) // 别人验了主人的战报
	noise := ts.newUser(t, ctx) // 噪音 verifier

	// 给主人造 12 场战报（> LIMIT 10，逼出排序边界）
	for i := 1; i <= 12; i++ {
		ts.exec(t, `INSERT INTO battle_records (user_id, level_id, result, replay_hash)
		            VALUES ($1, 1, 'win', $2)`, owner, fmt.Sprintf("t7_owner_%d", i))
	}
	// 别人的 60 场战报，承载噪音验真
	for i := 1; i <= 60; i++ {
		ts.exec(t, `INSERT INTO battle_records (user_id, level_id, result, replay_hash)
		            VALUES ($1, 1, 'win', $2)`, noise, fmt.Sprintf("t7_noise_%d", i))
	}
	// 目标 verifier（mine）验了 15 条别人的战报（> LIMIT 10）
	for i := 1; i <= 15; i++ {
		ts.exec(t, `INSERT INTO replay_verifications
		            (battle_id, verifier_id, expected_hash, actual_hash, matched)
		            SELECT id, $2, 'e', $3, true
		            FROM battle_records WHERE replay_hash = $1`,
			fmt.Sprintf("t7_noise_%d", i), mine, fmt.Sprintf("mine_ver_%d", i))
	}
	// 别人（other）验了主人全部 12 场战报（> LIMIT 10）
	for i := 1; i <= 12; i++ {
		ts.exec(t, `INSERT INTO replay_verifications
		            (battle_id, verifier_id, expected_hash, actual_hash, matched)
		            SELECT id, $2, 'e', $3, true
		            FROM battle_records WHERE replay_hash = $1`,
			fmt.Sprintf("t7_owner_%d", i), other, fmt.Sprintf("owner_ver_%d", i))
	}
	// ⚠️ 重叠行：主人自己（mine）也验了自己一场战报 —— 两路都会命中，
	// 旧 OR 只出一次，新 UNION 也必须只出一次（UNION ALL 会在这里露馅）。
	ts.exec(t, `INSERT INTO replay_verifications
	            (battle_id, verifier_id, expected_hash, actual_hash, matched)
	            SELECT id, $2, 'e', 'overlap', true
	            FROM battle_records WHERE replay_hash = $1`, "t7_owner_7", mine)
	// 噪音：别的 verifier 验了 5000 条。
	// ⚠️ 行数必须够多：表只有两百多行时优化器对全表 Seq Scan 的估价
	// 比走索引还低，计划断言会「因为数据太少」而红，而不是因为缺索引。
	ts.exec(t, `INSERT INTO replay_verifications
	            (battle_id, verifier_id, expected_hash, actual_hash, matched)
	            SELECT b.id, $2, 'e', 'noise_' || g, true
	            FROM generate_series(1, 5000) g
	            JOIN battle_records b
	              ON b.user_id = $1 AND b.replay_hash = 't7_noise_' || ((g % 60) + 1)`,
		noise, noise)
	ts.exec(t, `ANALYZE replay_verifications`)
	ts.exec(t, `ANALYZE battle_records`)

	const newSQL = `
		WITH mine AS (
		    SELECT id, battle_id, verifier_id, admin_verifier_id,
		           expected_hash, actual_hash, matched, created_at
		    FROM replay_verifications
		    WHERE verifier_id = $1
		    ORDER BY id DESC LIMIT 10
		), battles AS (
		    SELECT rv.id, rv.battle_id, rv.verifier_id, rv.admin_verifier_id,
		           rv.expected_hash, rv.actual_hash, rv.matched, rv.created_at
		    FROM replay_verifications rv
		    WHERE rv.battle_id IN (SELECT id FROM battle_records WHERE user_id = $1)
		    ORDER BY rv.id DESC LIMIT 10
		)
		SELECT * FROM (
		    SELECT * FROM mine
		    UNION
		    SELECT * FROM battles
		) u
		ORDER BY id DESC LIMIT 10`
	const oldSQL = `
		SELECT id, battle_id, verifier_id, admin_verifier_id,
		       expected_hash, actual_hash, matched, created_at
		FROM replay_verifications
		WHERE verifier_id = $1
		   OR battle_id IN (SELECT id FROM battle_records WHERE user_id = $1)
		ORDER BY id DESC LIMIT 10`

	// —— 判据 1：旧 OR 查询用不上 verifier 索引；新查询的 verifier 分支必须命中 ——
	//
	// ⚠️ 审计里写的是「OR → Seq Scan」，但实测（PG16，本夹具 5000+ 行）优化器
	// 选的是**倒扫主键 + Filter**：同样一行行过滤、同样用不上 verifier_id 索引，
	// 表再大时比 Seq Scan 更糟。所以这里断言的是本质（旧查询没有索引条件），
	// 而不是某个特定计划节点名。
	oldPlan := explainText(t, ts, ctx, oldSQL, owner)
	if strings.Contains(oldPlan, "idx_replay_verifications_verifier_id_id") ||
		strings.Contains(oldPlan, "Index Cond: (verifier_id") {
		t.Fatalf("旧 OR 查询不该能用上 verifier_id 索引（这正是要修的问题）：\n%s", oldPlan)
	}
	if !strings.Contains(oldPlan, "Filter:") {
		t.Fatalf("旧 OR 查询应在扫描后逐行过滤（Filter）：\n%s", oldPlan)
	}
	planText := explainText(t, ts, ctx, newSQL, owner)
	if !strings.Contains(planText, "idx_replay_verifications_verifier_id_id") ||
		!strings.Contains(planText, "Index Cond: (verifier_id") {
		t.Fatalf("新查询没有命中 verifier_id 索引（仅看无 Seq Scan 不够，倒扫主键+Filter 也不算）：\n%s", planText)
	}

	// —— 判据 2：与旧 OR 查询的结果集合 / 顺序 / 去重完全一致 ——
	newIDs := queryIDs(t, ts, ctx, newSQL, owner)
	oldIDs := queryIDs(t, ts, ctx, oldSQL, owner)
	if len(newIDs) == 0 {
		t.Fatal("新查询返回空集 —— 测试数据没造好或查询条件写错")
	}
	if !sameIDs(newIDs, oldIDs) {
		t.Fatalf("查询整形改变了语义：\n旧: %v\n新: %v", oldIDs, newIDs)
	}
	// 重叠行（t7_owner_7 上 mine 的验真）只应出现一次 ——
	// 用 SQL 侧计数核对：两路都命中的那条 id 在结果里出现一次。
	var dupCheck int
	if err := ts.pool.QueryRow(ctx, `
		SELECT count(*) FROM (
		    SELECT id FROM replay_verifications
		    WHERE verifier_id = $1
		      AND battle_id IN (SELECT id FROM battle_records WHERE user_id = $2)
		) overlap`, mine, owner).Scan(&dupCheck); err != nil {
		t.Fatalf("统计重叠行失败：%v", err)
	}
	if dupCheck == 0 {
		t.Fatal("测试数据缺少重叠行 —— UNION 去重分支没有被真正覆盖")
	}
	seen := make(map[int64]bool)
	for _, id := range newIDs {
		if seen[id] {
			t.Fatalf("结果里出现重复 id=%d —— UNION 去重失效", id)
		}
		seen[id] = true
	}

	// —— 判据 3：走 Service 入口，确保整形后的 SQL 真的被AdminUserDetail 用到 ——
	d, err := ts.AdminUserDetail(ctx, owner)
	if err != nil {
		t.Fatalf("AdminUserDetail 失败：%v", err)
	}
	if len(d.Verifications) == 0 {
		t.Fatal("AdminUserDetail 的最近验真为空 —— 夹具没造好或 SQL 漏了参数")
	}
	if len(d.Verifications) > 10 {
		t.Fatalf("最近验真应最多 10 条，实际 %d", len(d.Verifications))
	}
	for i := 1; i < len(d.Verifications); i++ {
		if d.Verifications[i-1].ID <= d.Verifications[i].ID {
			t.Fatalf("最近验真必须按 id DESC：%v", d.Verifications)
		}
	}
}

func sameIDs(a, b []int64) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

// explainText 返回 EXPLAIN 的计划文本。
func explainText(t *testing.T, ts *testService, ctx context.Context, sql string, userID int64) string {
	t.Helper()
	rows, err := ts.pool.Query(ctx, "EXPLAIN "+sql, userID)
	if err != nil {
		t.Fatalf("EXPLAIN 失败（%s）：%v", sql, err)
	}
	defer rows.Close()
	var plan strings.Builder
	for rows.Next() {
		var line string
		if err := rows.Scan(&line); err != nil {
			t.Fatalf("扫描 EXPLAIN 失败：%v", err)
		}
		plan.WriteString(line)
		plan.WriteString("\n")
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("EXPLAIN 迭代失败：%v", err)
	}
	return plan.String()
}

// queryIDs 按 id DESC 返回 SQL 结果的 id 序列。
func queryIDs(t *testing.T, ts *testService, ctx context.Context, sql string, userID int64) []int64 {
	t.Helper()
	rows, err := ts.pool.Query(ctx, sql, userID)
	if err != nil {
		t.Fatalf("查询结果失败：%v", err)
	}
	defer rows.Close()
	var ids []int64
	for rows.Next() {
		var id, battleID, verifierID int64
		var adminID *int64
		var expected, actual string
		var matched bool
		var createdAt any
		if err := rows.Scan(&id, &battleID, &verifierID, &adminID,
			&expected, &actual, &matched, &createdAt); err != nil {
			t.Fatalf("扫描结果失败：%v", err)
		}
		ids = append(ids, id)
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("迭代结果失败：%v", err)
	}
	return ids
}
