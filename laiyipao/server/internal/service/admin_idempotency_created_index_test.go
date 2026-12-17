// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 幂等键表过期清理的索引（迁移 00040）。
//
// RunIdempotent 每次带 key 的写请求都在业务事务里顺带清理过期行：
//
//	DELETE FROM admin_idempotency_keys
//	 WHERE ctid IN (SELECT ctid FROM admin_idempotency_keys
//	                 WHERE created_at < now() - $1::interval LIMIT 100)
//
// 表上只有主键 (endpoint, key)，没有 created_at 索引 → 每次都是全表 Seq Scan。
// 稳态下几乎没有过期行可删，最坏情况恰好是常态：扫完整张表、删 0 行。
// 它串在业务事务里，玩家购买路径此时正持着钱包行锁，扫描时间直接变成锁持有时间。
//
// 实测（5 万行全部未过期）：Seq Scan 3.66ms → Index Scan 0.29ms。

import (
	"context"
	"strings"
	"testing"
)

// idemCleanupSQL 与 idempotency.go 里的清理语句逐字同形。
const idemCleanupSQL = `DELETE FROM admin_idempotency_keys
	WHERE ctid IN (SELECT ctid FROM admin_idempotency_keys
	                WHERE created_at < now() - interval '24 hours' LIMIT 100)`

func TestAdminIdempotencyCreatedIndex(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// 5 万行未过期的幂等键：稳态规模，清理子查询要在它们里面找过期行。
	ts.exec(t, `INSERT INTO admin_idempotency_keys (endpoint, key, request_hash, status, response, created_at)
	            SELECT 'idx.ep', 'k' || g, 'h', 200, '{}', now()
	              FROM generate_series(1, 50000) g`)
	// 150 行已过期：一次清理只删 100 行（LIMIT），其余留着等下一轮。
	ts.exec(t, `INSERT INTO admin_idempotency_keys (endpoint, key, request_hash, status, response, created_at)
	            SELECT 'idx.ep', 'old' || g, 'h', 200, '{}', now() - interval '48 hours'
	              FROM generate_series(1, 150) g`)
	ts.exec(t, `ANALYZE admin_idempotency_keys`)

	plan := explainPlanText(t, ts.pool, ctx, idemCleanupSQL)
	if !strings.Contains(plan, "idx_admin_idempotency_created") {
		t.Fatalf("清理子查询没有走 created_at 索引：\n%s", plan)
	}
	if strings.Contains(plan, "Seq Scan on admin_idempotency_keys") {
		t.Fatalf("清理子查询仍是全表扫描：\n%s", plan)
	}

	if err := ts.pool.QueryRow(ctx, `
		SELECT indexdef FROM pg_indexes
		 WHERE schemaname = current_schema() AND indexname = 'idx_admin_idempotency_created'`).
		Scan(new(string)); err != nil {
		t.Fatalf("缺少迁移 00040 建的 idx_admin_idempotency_created：%v", err)
	}

	// 语义：一次只删 100 行过期数据，未过期的行一行不动。
	before := ts.scalar(t, ctx, `SELECT COUNT(*) FROM admin_idempotency_keys`)
	if expired := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM admin_idempotency_keys WHERE created_at < now() - interval '24 hours'`); expired != 150 {
		t.Fatalf("前置：应有过期行 150，实际 %d", expired)
	}
	tag, err := ts.pool.Exec(ctx, idemCleanupSQL)
	if err != nil {
		t.Fatalf("执行清理失败：%v", err)
	}
	if got := tag.RowsAffected(); got != 100 {
		t.Fatalf("一次清理应删 100 行（LIMIT 100），实际 %d", got)
	}
	if after := ts.scalar(t, ctx, `SELECT COUNT(*) FROM admin_idempotency_keys`); after != before-100 {
		t.Fatalf("清理后总行数 = %d，期望 %d（只该少 100 行）", after, before-100)
	}
	if fresh := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM admin_idempotency_keys WHERE created_at >= now() - interval '24 hours'`); fresh != 50000 {
		t.Fatalf("未过期行被误删：剩 %d，期望 50000", fresh)
	}
}
