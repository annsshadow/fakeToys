// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package main

// 埋点明细保留期的数据库集成测试。
//
// 判据：
//   - 迁移 00039 的 (occurred_at) 索引存在（批量删除靠它线性推进）；
//   - dry-run 只统计，明细一行都不动；
//   - apply 只删超过保留期的行，保留期内的原样留下；
//   - 小 batch 也把多批删干净。

import (
	"bytes"
	"context"
	"io"
	"testing"
	"time"
)

func TestParseOptsClientEventsDays(t *testing.T) {
	if _, err := parseOptsTo([]string{"--days", "30", "--client-events-days", "3"}, io.Discard); err == nil {
		t.Fatal("--client-events-days 3 应被拒绝")
	}
	// F2（t129 复核）：下限与表注释/接收侧迟到判定同源，是 90 不是 7。
	if _, err := parseOptsTo([]string{"--days", "30", "--client-events-days", "89"}, io.Discard); err == nil {
		t.Fatal("--client-events-days 89 应被拒绝（不得短于 90 天设计保留期）")
	}
	o, err := parseOptsTo([]string{"--days", "30", "--client-events-days", "90"}, io.Discard)
	if err != nil {
		t.Fatalf("解析失败：%v", err)
	}
	if o.ClientEvents != 90 {
		t.Fatalf("--client-events-days 应解析为 90，实际 %d", o.ClientEvents)
	}
	if o, err := parseOptsTo([]string{"--days", "30"}, io.Discard); err != nil || o.ClientEvents != 0 {
		t.Fatalf("不给 --client-events-days 时应为 0（不清理），实际 (%d, %v)", o.ClientEvents, err)
	}
}

// F3（t129 复核）：--table 必须作用于埋点明细块，且不能与其他块的开关互相打架。
func TestParseOptsTableScopesEveryBlock(t *testing.T) {
	if _, err := parseOptsTo([]string{"--days", "30", "--table=client_events"}, io.Discard); err == nil {
		t.Fatal("--table=client_events 未给 --client-events-days 时应报错（否则什么都不发生）")
	}
	o, err := parseOptsTo([]string{"--days", "30", "--table=client_events", "--client-events-days", "90"}, io.Discard)
	if err != nil || o.Target != "client_events" || o.ClientEvents != 90 {
		t.Fatalf("应接受 --table=client_events --client-events-days=90，实际 %+v err=%v", o, err)
	}
	if _, err := parseOptsTo([]string{"--days", "30", "--table=refresh_tokens"}, io.Discard); err == nil {
		t.Fatal("--table=refresh_tokens 未给 --expired-tokens 时应报错")
	}
	if _, err := parseOptsTo([]string{"--days", "30", "--table=refresh_tokens", "--expired-tokens"}, io.Discard); err != nil {
		t.Fatalf("--table=refresh_tokens --expired-tokens 应被接受：%v", err)
	}
	if _, err := parseOptsTo([]string{"--days", "30", "--table=battle_records", "--client-events-days", "90"}, io.Discard); err == nil {
		t.Fatal("--table=battle_records 与 --client-events-days 冲突时应报错（不能静默跳过）")
	}
	if _, err := parseOptsTo([]string{"--days", "30", "--table=battle_records", "--archive-wallet-flows"}, io.Discard); err == nil {
		t.Fatal("--archive-wallet-flows 不能与 --table 同用时未报错")
	}
	if _, err := parseOptsTo([]string{"--days", "30", "--table=wallet_flows"}, io.Discard); err == nil {
		t.Fatal("--table=wallet_flows 必须仍被拒绝")
	}
}

func TestPruneClientEvents(t *testing.T) {
	db := openPruneScratchDB(t)
	ctx := context.Background()

	// 迁移 00039：没有索引，批量删除每批都要全表扫。
	var idx int
	if err := db.Pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM pg_indexes WHERE indexname = 'idx_client_events_occurred'`).Scan(&idx); err != nil {
		t.Fatalf("查询索引失败：%v", err)
	}
	if idx != 1 {
		t.Fatal("缺少迁移 00039 建的索引 idx_client_events_occurred")
	}

	var uid int64
	if err := db.Pool.QueryRow(ctx,
		`INSERT INTO users (guest_token, nickname, is_guest, last_login_at)
		 VALUES ($1, $2, TRUE, now()) RETURNING id`,
		"prune_client_events", "埋点清理测试").Scan(&uid); err != nil {
		t.Fatalf("插入用户失败：%v", err)
	}
	if _, err := db.Pool.Exec(ctx, `DELETE FROM client_events`); err != nil {
		t.Fatalf("清空 client_events 失败：%v", err)
	}

	old := time.Now().AddDate(0, 0, -100)
	recent := time.Now().AddDate(0, 0, -1)
	insert := func(id string, at time.Time) {
		t.Helper()
		if _, err := db.Pool.Exec(ctx,
			`INSERT INTO client_events (event_id, user_id, event, props, occurred_at)
			 VALUES ($1, $2, 'page_view', '{}'::jsonb, $3)`, id, uid, at); err != nil {
			t.Fatalf("插入埋点 %s 失败：%v", id, err)
		}
	}
	// 3 条过期（batch=2 时能走到第二批）+ 1 条保留。
	for i := 0; i < 3; i++ {
		insert("old-"+string(rune('a'+i)), old)
	}
	insert("recent", recent)

	// dry-run：只统计不删。
	var out bytes.Buffer
	if err := run(ctx, db, opts{Days: 100000, Batch: 2, ClientEvents: 90}, &out); err != nil {
		t.Fatalf("dry-run 失败：%v", err)
	}
	if got := countTable(t, db, "client_events"); got != 4 {
		t.Fatalf("dry-run 不应删除，client_events 仍有 %d 行", got)
	}

	// apply：过期行删干净，保留期内留下。
	out.Reset()
	if err := run(ctx, db, opts{Days: 100000, Batch: 2, ClientEvents: 90, Apply: true}, &out); err != nil {
		t.Fatalf("apply 失败：%v", err)
	}
	if got := countTable(t, db, "client_events"); got != 1 {
		t.Fatalf("应只剩 1 行，实际 %d", got)
	}
	var id string
	if err := db.Pool.QueryRow(ctx, `SELECT event_id FROM client_events`).Scan(&id); err != nil {
		t.Fatalf("读取剩余埋点失败：%v", err)
	}
	if id != "recent" {
		t.Fatalf("应保留 recent，实际 %q", id)
	}

	// 再跑一次：幂等，0 行可删。
	if err := run(ctx, db, opts{Days: 100000, Batch: 2, ClientEvents: 90, Apply: true}, &out); err != nil {
		t.Fatalf("重复 apply 失败：%v", err)
	}
}

// F3：--table 选中别的表时，埋点明细块不执行。
func TestPruneTableOnlySkipsClientEvents(t *testing.T) {
	db := openPruneScratchDB(t)
	ctx := context.Background()

	var uid int64
	if err := db.Pool.QueryRow(ctx,
		`INSERT INTO users (guest_token, nickname, is_guest, last_login_at)
		 VALUES ('prune_table_scope', '表作用域', TRUE, now()) RETURNING id`).Scan(&uid); err != nil {
		t.Fatalf("插入用户失败：%v", err)
	}
	if _, err := db.Pool.Exec(ctx,
		`INSERT INTO client_events (event_id, user_id, event, props, occurred_at)
		 VALUES ('scope-old', $1, 'page_view', '{}'::jsonb, now() - interval '200 days')`, uid); err != nil {
		t.Fatalf("插入埋点失败：%v", err)
	}

	var out bytes.Buffer
	if err := run(ctx, db, opts{Days: 100000, Batch: 100, Target: "battle_records",
		ClientEvents: 90, Apply: true}, &out); err != nil {
		t.Fatalf("run 失败：%v", err)
	}
	if got := countTable(t, db, "client_events"); got < 1 {
		t.Fatal("--table=battle_records 时不应清理 client_events")
	}
}
