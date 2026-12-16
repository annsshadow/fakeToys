// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 后台兑换码批量生成的服务层测试（2026-11-01 新一轮第 57 轮）。
//
// 关键行为锚点：
//   - 一次生成 count 个不重复的随机码；
//   - 奖励/次数上限/过期时间与单个创建一致；
//   - count 越界（<=0 或 >100）报 ErrBadInput；
//   - 库故障必须报错而不是静默返回空列表。

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
)

// R27：单个创建撞唯一约束（23505）必须归类为输入错误（400），
// 而不是 HTTP 层统一映射的 500「服务内部错误」。
func TestAdminCreateRedeemCodeDuplicateIsBadInput(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	code := fmt.Sprintf("DUP_%d", time.Now().UnixNano())
	if _, err := ts.AdminCreateRedeemCode(ctx, code, map[string]int{"coin": 100}, 1, nil); err != nil {
		t.Fatalf("首次创建应成功：%v", err)
	}

	_, err := ts.AdminCreateRedeemCode(ctx, code, map[string]int{"coin": 100}, 1, nil)
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("重复码应返回 ErrBadInput（HTTP 400），实际 %v", err)
	}
	if !strings.Contains(err.Error(), "已存在") {
		t.Errorf("错误信息应说明已存在，实际 %q", err.Error())
	}

	// 失败的 INSERT 不应留下第二行。
	var n int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM redeem_codes WHERE code = $1`, code).Scan(&n); err != nil {
		t.Fatalf("统计失败：%v", err)
	}
	if n != 1 {
		t.Fatalf("重复创建后应仍为 1 行，实际 %d", n)
	}
}

func TestAdminCreateRedeemCodesBatch(t *testing.T) {
	ts := openScratchService(t) // 一次性库，避免共享库数据干扰
	ctx := context.Background()

	expiresAt := time.Now().Add(24 * time.Hour).UTC().Truncate(time.Second)
	items, err := ts.AdminCreateRedeemCodes(ctx, 10, map[string]int{"coin": 100, "gem": 5}, 3, &expiresAt)
	if err != nil {
		t.Fatalf("批量生成失败：%v", err)
	}
	if len(items) != 10 {
		t.Fatalf("应生成 10 个码，实际 %d", len(items))
	}
	// 码不重复且格式正确（12 位，字符集无 0/O/1/I）
	seen := map[string]bool{}
	for _, it := range items {
		if seen[it.Code] {
			t.Errorf("出现重复码：%s", it.Code)
		}
		seen[it.Code] = true
		if len(it.Code) != 12 {
			t.Errorf("码长度应为 12，实际 %q（%d）", it.Code, len(it.Code))
		}
		for _, ch := range it.Code {
			if ch == '0' || ch == 'O' || ch == '1' || ch == 'I' {
				t.Errorf("码包含易混淆字符 %q：%s", string(ch), it.Code)
			}
		}
		if it.Reward["coin"] != 100 || it.Reward["gem"] != 5 {
			t.Errorf("奖励不正确：%+v", it.Reward)
		}
		if it.MaxUses != 3 {
			t.Errorf("次数上限应为 3，实际 %d", it.MaxUses)
		}
		if it.ExpiresAt == nil || !it.ExpiresAt.Equal(expiresAt) {
			t.Errorf("过期时间不正确：%v", it.ExpiresAt)
		}
		if !it.Enabled {
			t.Error("新生成的码应默认启用（Enabled=true）")
		}
	}
}

func TestAdminCreateRedeemCodesBatchInvalidCount(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	if _, err := ts.AdminCreateRedeemCodes(ctx, 0, map[string]int{"coin": 1}, 1, nil); err == nil {
		t.Error("count=0 应报错")
	}
	if _, err := ts.AdminCreateRedeemCodes(ctx, 101, map[string]int{"coin": 1}, 1, nil); err == nil {
		t.Error("count=101 应报错")
	}
}

// TestAdminCreateRedeemCodesBatchIsAtomic 批量中途失败必须整批回滚。
//
// 改前逐条 autocommit：第 5 条 INSERT 失败时接口报错，但前 4 个码已提交 ——
// 运营拿不到清单（不知道哪些码生效），重试又生成新码，旧码仍可兑换。
func TestAdminCreateRedeemCodesBatchIsAtomic(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// 用触发器在第 5 条 INSERT 注入失败，模拟批量中途库故障。
	ts.exec(t, `CREATE TABLE svc_redeem_insert_counter (n int NOT NULL)`)
	ts.exec(t, `INSERT INTO svc_redeem_insert_counter VALUES (0)`)
	ts.exec(t, `CREATE OR REPLACE FUNCTION svc_fail_redeem_insert() RETURNS trigger
		LANGUAGE plpgsql AS $$
		BEGIN
			UPDATE svc_redeem_insert_counter SET n = n + 1;
			IF (SELECT n FROM svc_redeem_insert_counter) >= 5 THEN
				RAISE EXCEPTION 'injected redeem insert failure';
			END IF;
			RETURN NEW;
		END $$`)
	ts.exec(t, `CREATE TRIGGER svc_fail_redeem_insert BEFORE INSERT ON redeem_codes
		FOR EACH ROW EXECUTE FUNCTION svc_fail_redeem_insert()`)

	if _, err := ts.AdminCreateRedeemCodes(ctx, 10, map[string]int{"coin": 7}, 1, nil); err == nil {
		t.Fatal("触发器注入失败后批量生成必须报错")
	}
	var n int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM redeem_codes WHERE reward->>'coin' = '7'`).Scan(&n); err != nil {
		t.Fatalf("统计兑换码失败：%v", err)
	}
	if n != 0 {
		t.Fatalf("批量中途失败必须整批回滚，实际残留 %d 个码（改前会留 4 个）", n)
	}

	ts.exec(t, `DROP TRIGGER svc_fail_redeem_insert ON redeem_codes`)
	ts.exec(t, `DROP FUNCTION svc_fail_redeem_insert()`)
	items, err := ts.AdminCreateRedeemCodes(ctx, 10, map[string]int{"coin": 7}, 1, nil)
	if err != nil || len(items) != 10 {
		t.Fatalf("移除触发器后应成功生成 10 个，实际 %d（err=%v）", len(items), err)
	}
}

func TestAdminCreateRedeemCodesBatchBrokenPool(t *testing.T) {
	ts := openBrokenService(t)
	ctx := context.Background()

	if _, err := ts.AdminCreateRedeemCodes(ctx, 3, map[string]int{"coin": 1}, 1, nil); err == nil {
		t.Fatal("连接池已关闭时批量生成必须报错")
	}
}

// TestAdminCreateRedeemCodesBatchConflictRetry 验证唯一冲突（23505）不改变批量语义：
// 用 BEFORE INSERT 触发器强制前几行撞一个已存在的码，确认这些行被
// ON CONFLICT DO NOTHING 跳过、换码补齐，最终仍凑够 count 个互不相同的码，
// 且事务没有被判 aborted（后续 INSERT 照常成功）。
//
// 这是改前 savepoint 隔离 23505 与改后 ON CONFLICT DO NOTHING 必须共同
// 满足的契约：「单个码冲突不影响其它码」。
func TestAdminCreateRedeemCodesBatchConflictRetry(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	const collideCode = "ZZCONFLICTSEED1" // 预置冲突码（TEXT 列无格式约束）
	ts.exec(t, `INSERT INTO redeem_codes (code, reward, max_uses)
		VALUES ($1, '{"coin":1}'::jsonb, 1)`, collideCode)

	ts.exec(t, `CREATE TABLE svc_collide_counter (n int NOT NULL)`)
	ts.exec(t, `INSERT INTO svc_collide_counter VALUES (0)`)
	ts.exec(t, `CREATE OR REPLACE FUNCTION svc_force_collide() RETURNS trigger
		LANGUAGE plpgsql AS $$
		BEGIN
			UPDATE svc_collide_counter SET n = n + 1;
			IF (SELECT n FROM svc_collide_counter) <= 3 THEN
				NEW.code := '`+collideCode+`';
			END IF;
			RETURN NEW;
		END $$`)
	ts.exec(t, `CREATE TRIGGER svc_force_collide BEFORE INSERT ON redeem_codes
		FOR EACH ROW EXECUTE FUNCTION svc_force_collide()`)
	defer func() {
		ts.exec(t, `DROP TRIGGER svc_force_collide ON redeem_codes`)
		ts.exec(t, `DROP FUNCTION svc_force_collide()`)
	}()

	items, err := ts.AdminCreateRedeemCodes(ctx, 10, map[string]int{"coin": 9}, 1, nil)
	if err != nil {
		t.Fatalf("冲突重试后批量生成应成功：%v", err)
	}
	if len(items) != 10 {
		t.Fatalf("换码补齐后应有 10 个码，实际 %d", len(items))
	}
	seen := map[string]bool{}
	for _, it := range items {
		if it.Code == collideCode {
			t.Fatalf("不应把预置的冲突码 %s 当成本批生成的码返回", collideCode)
		}
		if seen[it.Code] {
			t.Fatalf("返回了重复码：%s", it.Code)
		}
		seen[it.Code] = true
		var n int
		if err := ts.pool.QueryRow(ctx,
			`SELECT COUNT(*) FROM redeem_codes WHERE code = $1`, it.Code).Scan(&n); err != nil {
			t.Fatalf("统计码 %s 失败：%v", it.Code, err)
		}
		if n != 1 {
			t.Fatalf("码 %s 应恰好落 1 行，实际 %d", it.Code, n)
		}
	}
	var seedCount int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM redeem_codes WHERE code = $1`, collideCode).Scan(&seedCount); err != nil {
		t.Fatalf("统计预置码失败：%v", err)
	}
	if seedCount != 1 {
		t.Fatalf("预置冲突码应仍为 1 行（没被重复插入），实际 %d", seedCount)
	}
}

// TestAdminCreateRedeemCodesBatchSingleRoundTrip 验证 100 个码的正常路径只发
// 1 次批量 Query（无 per-code savepoint、无逐条 QueryRow），守住
// 「往返 300 → 1」的收敛目标；回归到逐条插入会在这里变红。
func TestAdminCreateRedeemCodesBatchSingleRoundTrip(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	reward := map[string]int{"coin": 3}
	raw, err := json.Marshal(reward)
	if err != nil {
		t.Fatalf("marshal reward: %v", err)
	}

	err = ts.DB.Tx(ctx, func(tx pgx.Tx) error {
		ct := &countingTx{Tx: tx}
		items, err := ts.createRedeemCodesTx(ctx, ct, 100, raw, reward, 1, nil, nil)
		if err != nil {
			return err
		}
		if len(items) != 100 {
			t.Fatalf("应生成 100 个码，实际 %d", len(items))
		}
		if ct.queries != 1 {
			t.Errorf("100 个码应只发 1 次批量 Query 往返，实际 %d 次（回归到逐条/savepoint 会 >1）", ct.queries)
		}
		return nil
	})
	if err != nil {
		t.Fatalf("批量建码失败：%v", err)
	}
}
