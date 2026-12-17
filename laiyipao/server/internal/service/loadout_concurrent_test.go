// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"testing"
	"time"
)

// SaveLoadout 是「整组替换」：先删掉该玩家的全部槽位，再插入本次提交的槽位。
// 但两条并发的整组替换并没有共同的串行化点：
//
//	Tx1: DELETE 旧行 → INSERT slot0=a → 提交
//	Tx2: DELETE 的扫描在 Tx1 提交前就开始了（等旧行锁），Tx1 新插的 slot0=a
//	     不在 Tx2 的语句快照里 → Tx2 不会被它挡住，也不删它
//	     → INSERT slot1=b → 提交
//
// 两条都返回成功，落库却是 [a, b, 0, 0] —— 两边都没提交过这个混合态。
// 玩家在两次「保存出战配置」之间切换/连点时，会得到一个没有任何请求
// 要求过的构筑，而槽位直接进 replay_hash，后续战报按错误构筑结算。
//
// 这里用第三条连接先锁住旧槽位，并确认两条 SaveLoadout 都已经卡在锁上，
// 再同时放行 —— 不靠 sleep 猜并发窗口。
func TestSaveLoadoutConcurrentDoesNotMixSlots(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)

	// 保证该玩家至少拥有两个主动技能（新号默认技能表可能变化，不写死 id）。
	ts.exec(t, `INSERT INTO user_skills (user_id, skill_id)
		SELECT $1, id FROM skills WHERE kind = 'active' ORDER BY id LIMIT 2
		ON CONFLICT (user_id, skill_id) DO NOTHING`, uid)
	var skills []int
	if err := ts.pool.QueryRow(ctx, `
		SELECT array_agg(skill_id ORDER BY skill_id) FROM (
			SELECT us.skill_id
			  FROM user_skills us JOIN skills s ON s.id = us.skill_id
			 WHERE us.user_id = $1 AND s.kind = 'active'
			 ORDER BY us.skill_id LIMIT 2) q`, uid).Scan(&skills); err != nil {
		t.Fatalf("取主动技能失败：%v", err)
	}
	if len(skills) < 2 {
		t.Fatalf("种子主动技能不足 2 个：%v", skills)
	}
	a, b := skills[0], skills[1]

	if _, err := ts.SaveLoadout(ctx, uid, SaveLoadoutInput{SkillIDs: []int{a}}); err != nil {
		t.Fatalf("预置槽位失败：%v", err)
	}

	// 第三条连接锁住旧槽位（slot0=a），让随后两个事务的 DELETE 都停在旧行上。
	blockerConn, err := ts.pool.Acquire(ctx)
	if err != nil {
		t.Fatalf("取锁连接失败：%v", err)
	}
	defer blockerConn.Release()
	btx, err := blockerConn.Begin(ctx)
	if err != nil {
		t.Fatalf("开锁事务失败：%v", err)
	}
	blockerOpen := true
	defer func() {
		if blockerOpen {
			_ = btx.Rollback(context.Background())
		}
	}()
	if _, err := btx.Exec(ctx,
		`SELECT slot FROM user_skill_slots WHERE user_id = $1 FOR UPDATE`, uid); err != nil {
		t.Fatalf("锁旧槽位失败：%v", err)
	}

	type loadoutCall struct {
		name  string
		slots []int
		err   error
	}
	results := make(chan loadoutCall, 2)
	call := func(name string, slots []int) {
		got, err := ts.SaveLoadout(ctx, uid, SaveLoadoutInput{SkillIDs: slots})
		results <- loadoutCall{name: name, slots: got, err: err}
	}
	go call("slot0", []int{a})
	go call("slot1", []int{0, b})

	monConn, err := ts.pool.Acquire(ctx)
	if err != nil {
		t.Fatalf("取观察连接失败：%v", err)
	}
	waiting := 0
	deadline := time.Now().Add(5 * time.Second)
	for {
		if err := monConn.QueryRow(ctx, `
			SELECT COUNT(*) FROM pg_stat_activity
			 WHERE datname = current_database()
			   AND pid <> pg_backend_pid()
			   AND state = 'active'
			   AND wait_event_type = 'Lock'
			   AND (query LIKE 'DELETE FROM user_skill_slots%'
			        OR query LIKE 'SELECT id FROM users%')`).Scan(&waiting); err != nil {
			monConn.Release()
			t.Fatalf("读等待会话失败：%v", err)
		}
		if waiting >= 2 {
			break
		}
		if time.Now().After(deadline) {
			monConn.Release()
			t.Fatalf("两条并发保存未同时进入锁等待（观察到 %d 条），无法验证串行化", waiting)
		}
		time.Sleep(10 * time.Millisecond)
	}
	monConn.Release()

	if err := btx.Rollback(ctx); err != nil {
		t.Fatalf("释放旧槽位锁失败：%v", err)
	}
	blockerOpen = false

	r1, r2 := <-results, <-results
	for _, r := range []loadoutCall{r1, r2} {
		if r.err != nil {
			t.Fatalf("并发保存（%s）应串行成功，却失败：%v", r.name, r.err)
		}
	}

	final, err := ts.Loadout(ctx, uid)
	if err != nil {
		t.Fatalf("回读最终槽位失败：%v", err)
	}
	wantA := []int{a, 0, 0, 0}
	wantB := []int{0, b, 0, 0}
	eq := func(x, y []int) bool {
		if len(x) != len(y) {
			return false
		}
		for i := range x {
			if x[i] != y[i] {
				return false
			}
		}
		return true
	}
	if !eq(final, wantA) && !eq(final, wantB) {
		t.Fatalf("并发整组替换后落库槽位 %v 既不是 %v（%s 提交）也不是 %v（%s 提交）：两次保存被交错合并（两路返回：%v / %v）",
			final, wantA, r1.name, wantB, r2.name, r1.slots, r2.slots)
	}
}
