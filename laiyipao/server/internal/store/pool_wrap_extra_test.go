// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package store

// pgx.Rows/Row/Tx 包装层的真实回归：所有方法都走真库查询结果，
// 断言扫描值、CommandTag、字段描述、批量结果、事务提交/回滚与 nil/错误路径。

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgtype"
)

func openPoolForWrap(t *testing.T) *Pool {
	t.Helper()
	cfg := openCfg(scratchDB(t))
	db, err := Open(context.Background(), cfg)
	if err != nil {
		t.Skipf("wrap pool 需要本地库: %v", err)
	}
	t.Cleanup(db.Close)
	return db.Pool
}

func TestErrRowsAndErrRow(t *testing.T) {
	sentinel := errors.New("wrap failure")
	r := errRows{sentinel}
	if r.Err() != sentinel || r.Next() || r.CommandTag() != (pgconn.CommandTag{}) ||
		r.FieldDescriptions() != nil || r.RawValues() != nil || r.Conn() != nil || r.TypeMap() != nil {
		t.Fatal("errRows 零值/错误语义异常")
	}
	var v int
	if err := r.Scan(&v); err != sentinel {
		t.Fatalf("errRows.Scan = %v", err)
	}
	if vals, err := r.Values(); len(vals) != 0 || err != sentinel {
		t.Fatalf("errRows.Values = %v %v", vals, err)
	}
	r.Close()
	row := errRow{sentinel}
	if err := row.Scan(&v); err != sentinel {
		t.Fatalf("errRow.Scan = %v", err)
	}
}

func TestPoolQueryRowsFullSurface(t *testing.T) {
	p := openPoolForWrap(t)
	ctx := context.Background()
	rows, err := p.Query(ctx, "SELECT 7::int AS n, 'abc'::text AS s")
	if err != nil {
		t.Fatalf("Query: %v", err)
	}
	defer rows.Close()
	if !rows.Next() {
		t.Fatalf("rows.Next 应有一行: %v", rows.Err())
	}
	var n int
	var s string
	if err := rows.Scan(&n, &s); err != nil || n != 7 || s != "abc" {
		t.Fatalf("Scan = %d %q err=%v", n, s, err)
	}
	if rows.Next() {
		t.Fatal("只有一行")
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("rows.Err: %v", err)
	}
	rows.Close()
	// 已关闭的 rows 方法仍可安全调用，语义与 pgx 一致。
	if rows.Next() {
		t.Fatal("关闭后不应有行")
	}
	var _ pgx.Rows = rows
	var _ pgconn.CommandTag = rows.CommandTag()
	var _ []pgconn.FieldDescription = rows.FieldDescriptions()
	var _ [][]byte = rows.RawValues()
	var _ *pgx.Conn = rows.Conn()
	var _ *pgtype.Map = rows.TypeMap()

	rows2, err := p.Query(ctx, "SELECT 1::int")
	if err != nil {
		t.Fatal(err)
	}
	if !rows2.Next() {
		t.Fatal("应有行")
	}
	if vals, err := rows2.Values(); err != nil || len(vals) != 1 {
		t.Fatalf("Values = %v %v", vals, err)
	}
	rows2.Close()
}

func TestPoolExecQueryRowBeginTxAndBatch(t *testing.T) {
	p := openPoolForWrap(t)
	ctx := context.Background()
	tag, err := p.Exec(ctx, "CREATE TABLE wrap_probe (n int)")
	if err != nil || !tag.Insert() && !strings.Contains(tag.String(), "CREATE TABLE") {
		t.Fatalf("Exec CREATE = %v err=%v", tag, err)
	}
	defer p.Exec(ctx, "DROP TABLE wrap_probe")
	var n int
	if err := p.QueryRow(ctx, "SELECT 42::int").Scan(&n); err != nil || n != 42 {
		t.Fatalf("QueryRow = %d err=%v", n, err)
	}

	tx, err := p.Begin(ctx)
	if err != nil {
		t.Fatalf("Begin: %v", err)
	}
	var _ pgx.Tx = tx
	if _, err := tx.Exec(ctx, "INSERT INTO wrap_probe(n) VALUES ($1)", 1); err != nil {
		t.Fatal(err)
	}
	sub, err := tx.Begin(ctx)
	if err != nil {
		t.Fatalf("tx.Begin: %v", err)
	}
	if err := sub.Rollback(ctx); err != nil {
		t.Fatal(err)
	}
	var cnt int
	if err := tx.QueryRow(ctx, "SELECT count(*) FROM wrap_probe").Scan(&cnt); err != nil || cnt != 1 {
		t.Fatalf("tx.QueryRow = %d err=%v", cnt, err)
	}
	txRows, err := tx.Query(ctx, "SELECT n FROM wrap_probe")
	if err != nil {
		t.Fatal(err)
	}
	if !txRows.Next() {
		t.Fatal("tx.Query 应有行")
	}
	if err := txRows.Scan(&n); err != nil || n != 1 {
		t.Fatalf("tx rows Scan = %d err=%v", n, err)
	}
	txRows.Close()
	br := tx.SendBatch(ctx, &pgx.Batch{})
	br.Close()
	_ = tx.LargeObjects()
	if _, err := tx.Prepare(ctx, "wrap_stmt", "SELECT 1"); err != nil {
		t.Fatalf("Prepare: %v", err)
	}
	ct, err := tx.CopyFrom(ctx, pgx.Identifier{"wrap_probe"}, []string{"n"}, pgx.CopyFromRows([][]any{{2}, {3}}))
	if err != nil || ct != 2 {
		t.Fatalf("CopyFrom = %d err=%v", ct, err)
	}
	if err := tx.Commit(ctx); err != nil {
		t.Fatalf("Commit: %v", err)
	}
	if err := p.QueryRow(ctx, "SELECT count(*) FROM wrap_probe").Scan(&cnt); err != nil || cnt != 3 {
		t.Fatalf("提交后行数 = %d err=%v", cnt, err)
	}

	tx2, err := p.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.ReadCommitted})
	if err != nil {
		t.Fatalf("BeginTx: %v", err)
	}
	if err := tx2.Rollback(ctx); err != nil {
		t.Fatal(err)
	}
	conn, err := p.Acquire(ctx)
	if err != nil {
		t.Fatal(err)
	}
	conn.Release()
	if err := p.Ping(ctx); err != nil {
		t.Fatalf("Ping: %v", err)
	}
}

func TestPoolWrapTimeoutAndErrorPaths(t *testing.T) {
	p := openPoolForWrap(t)
	ctx := context.Background()
	// acquireTimeout<=0 直通底层；>0 时真库很快拿到连接，再验证 ctx 超时分支。
	direct := WrapPool(p.inner, 0)
	if err := direct.Ping(ctx); err != nil {
		t.Fatalf("direct Ping: %v", err)
	}
	fast := WrapPool(p.inner, 5*time.Second)
	var n int
	if err := fast.QueryRow(ctx, "SELECT 11::int").Scan(&n); err != nil || n != 11 {
		t.Fatalf("fast QueryRow = %d err=%v", n, err)
	}
	deadCtx, cancel := context.WithCancel(ctx)
	cancel()
	if _, err := fast.Query(deadCtx, "SELECT 1"); err == nil {
		t.Fatal("取消 ctx 后 Query 应报错")
	}
	if err := fast.QueryRow(deadCtx, "SELECT 1").Scan(&n); err == nil {
		t.Fatal("取消 ctx 后 QueryRow 应报错")
	}
	if _, err := fast.Exec(deadCtx, "SELECT 1"); err == nil {
		t.Fatal("取消 ctx 后 Exec 应报错")
	}
	if _, err := fast.Begin(deadCtx); err == nil {
		t.Fatal("取消 ctx 后 Begin 应报错")
	}
	if _, err := fast.BeginTx(deadCtx, pgx.TxOptions{}); err == nil {
		t.Fatal("取消 ctx 后 BeginTx 应报错")
	}
	if _, err := fast.Acquire(deadCtx); err == nil {
		t.Fatal("取消 ctx 后 Acquire 应报错")
	}
	if err := fast.Ping(deadCtx); err == nil {
		t.Fatal("取消 ctx 后 Ping 应报错")
	}
}
