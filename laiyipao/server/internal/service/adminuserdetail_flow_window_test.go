// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t70：AdminUserDetail 的「流水条数」与「最近流水」必须同源。
//
// 旧实现是两段并发查询：8) `SELECT COUNT(*) FROM wallet_flows WHERE user_id=$1`
// 与 11) 同表 ORDER BY id DESC LIMIT 10。两次查询各自拍快照，并发插入落在
// 中间时，响应会出现 flow_count < len(recent_flows)（例如「共 1 条」却列了
// 10 行）。本测试用一个 tracer 精确制造该窗口：
//   - 计数查询结束时，用独立连接插入 n 条流水并提交；
//   - 列表查询开始时**阻塞**，直到上述插入完成。
//
// 旧实现：计数=插入前，列表=插入后 → 必然不一致（RED）。
// 新实现：一条 `COUNT(*) OVER ()` 查询，两个 marker 都不再匹配 → 天然一致。
package service

import (
	"context"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
)

type flowCountWindowTracer struct {
	dsn    string
	userID int64
	n      int
	once   sync.Once
	done   chan struct{}
	err    error
}

type flowCountWindowKey struct{}

// countMarker 是旧实现计数查询的原文（新实现不含它）。
const flowCountWindowCountMarker = "SELECT COUNT(*) FROM wallet_flows WHERE user_id = $1"

// listMarker 只在旧实现的列表查询里出现：`reason, created_at` 后紧跟换行；
// 新实现同一位置是 `reason, created_at, COUNT(*) OVER () AS total`。
const flowCountWindowListMarker = "reason, created_at\n"

func (tr *flowCountWindowTracer) TraceQueryStart(ctx context.Context, _ *pgx.Conn, data pgx.TraceQueryStartData) context.Context {
	if strings.Contains(data.SQL, flowCountWindowCountMarker) {
		return context.WithValue(ctx, flowCountWindowKey{}, true)
	}
	if strings.Contains(data.SQL, flowCountWindowListMarker) {
		// 等计数查询先完成并插入新流水，保证列表一定看得到它们。
		select {
		case <-tr.done:
		case <-time.After(10 * time.Second):
		}
	}
	return ctx
}

func (tr *flowCountWindowTracer) TraceQueryEnd(ctx context.Context, _ *pgx.Conn, _ pgx.TraceQueryEndData) {
	if ctx.Value(flowCountWindowKey{}) != true {
		return
	}
	tr.once.Do(func() {
		defer close(tr.done)
		cctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		conn, err := pgx.Connect(cctx, tr.dsn)
		if err != nil {
			tr.err = err
			return
		}
		defer conn.Close(cctx)
		_, tr.err = conn.Exec(cctx, `
			INSERT INTO wallet_flows (user_id, currency, delta, balance, reason)
			SELECT $1, 'coin', 1, 1, 't70_concurrent'
			FROM generate_series(1, $2)`, tr.userID, tr.n)
	})
}

// TestAdminUserDetailFlowCountMatchesRecentFlows：flow_count 是总数、recent_flows
// 是它的前 10 行，任何时刻都必须满足 flow_count >= len(recent_flows)。
func TestAdminUserDetailFlowCountMatchesRecentFlows(t *testing.T) {
	dsn := packageTestDSN()
	if dsn == "" {
		t.Skip("需要 TEST_DATABASE_URL 以建立并发插入的独立连接")
	}
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	// grant 至少写入 1 条流水，旧实现的计数不会是 0。
	ts.grant(t, ctx, uid, map[string]int64{"coin": 100})

	tr := &flowCountWindowTracer{dsn: dsn, userID: uid, n: 10, done: make(chan struct{})}
	probe := openTracedService(t, dsn, tr)

	d, err := probe.AdminUserDetail(ctx, uid)
	if tr.err != nil {
		t.Fatalf("并发插入流水失败：%v", tr.err)
	}
	if err != nil {
		t.Fatalf("读玩家详情失败：%v", err)
	}
	if d.FlowCount < len(d.RecentFlows) {
		t.Errorf("流水条数(%d) < 最近流水行数(%d)：两段来自不同快照 —— t70 回归",
			d.FlowCount, len(d.RecentFlows))
	}
}

// TestAdminUserDetailFlowCountZero：0 条时 flow_count=0、recent_flows 为空，
// 合并查询后语义不变（窗口函数在没有行时不会给出 total）。
func TestAdminUserDetailFlowCountZero(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.exec(t, `DELETE FROM wallet_flows WHERE user_id = $1`, uid)

	d, err := ts.AdminUserDetail(ctx, uid)
	if err != nil {
		t.Fatalf("读玩家详情失败：%v", err)
	}
	if d.FlowCount != 0 || len(d.RecentFlows) != 0 {
		t.Errorf("0 条流水时应为 0/空，实际 count=%d rows=%d", d.FlowCount, len(d.RecentFlows))
	}
}
