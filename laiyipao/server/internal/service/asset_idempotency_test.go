// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// asset_idempotency_test.go — t657：玩家写资产端点的幂等契约守卫。
//
// 三条写资产端点（升级技能 / 熔炼 / 洗练）的「同一动作重放」必须只执行
// 一次：重复扣费、重复扣券、重复熔炼都是玩家资产损失。本文件的断言落点
// 都是**后果**（等级/余额/券/产物/流水），不是实现细节：
//
//   1. 串行重放：同 key 两次 → 资产只变一次、响应逐字节相同；
//   2. 并发重放：20 并发同 key → 恰好一次执行、其余重放同一响应；
//   3. 不同 key → 各执行一次（两个合法动作不能被误合并）；
//   4. 旧代码红：不带 key 的两次调用确实重复执行（证明幂等键是唯一
//      区分「重试」与「两次合法操作」的机制，而不是业务本身天然幂等）。

import (
	"bytes"
	"context"
	"fmt"
	"sync"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

func assetKey(tag string) string {
	return fmt.Sprintf("t657-%s-%d", tag, time.Now().UnixNano())
}

func assetHash(tag string) string {
	return HashRequestBody([]byte(tag))
}

// ---- 升级技能 ----

func TestUpgradeSkillIdemReplayUpgradesOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.exec(t, `UPDATE user_wallets SET coin = 999999999 WHERE user_id = $1`, uid)

	key, hash := assetKey("up"), assetHash("skill-1")
	before := ts.wallet(t, ctx, uid)
	body1, replayed1, err := ts.UpgradeSkillIdem(ctx, uid, 1, key, hash)
	if err != nil {
		t.Fatalf("首次升级失败：%v", err)
	}
	if replayed1 {
		t.Fatal("首次升级不该是重放")
	}
	after1 := ts.wallet(t, ctx, uid)

	body2, replayed2, err := ts.UpgradeSkillIdem(ctx, uid, 1, key, hash)
	if err != nil {
		t.Fatalf("重放失败：%v", err)
	}
	if !replayed2 {
		t.Fatal("同 key 同请求体的第二次升级必须标记为重放")
	}
	if !bytes.Equal(body1, body2) {
		t.Errorf("重放必须返回第一次的响应字节：\nfirst=%s\nsecond=%s", body1, body2)
	}
	after2 := ts.wallet(t, ctx, uid)
	if after2.Coin != after1.Coin {
		t.Errorf("重放不许二次扣费：首次后 %d，重放后 %d", after1.Coin, after2.Coin)
	}
	if got := ts.countFlowsByReason(t, ctx, uid, "skill_upgrade"); got != 1 {
		t.Errorf("skill_upgrade 流水应只 1 条，实际 %d（before=%d）", got, before.Coin)
	}
	var level int
	if err := ts.pool.QueryRow(ctx,
		`SELECT level FROM user_skills WHERE user_id=$1 AND skill_id=1`, uid).Scan(&level); err != nil {
		t.Fatalf("读技能等级失败：%v", err)
	}
	if level != 2 {
		t.Errorf("技能 1 应只升到 2 级，实际 %d", level)
	}
}

func TestUpgradeSkillIdemConcurrentExactlyOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.exec(t, `UPDATE user_wallets SET coin = 999999999 WHERE user_id = $1`, uid)

	key, hash := assetKey("up-race"), assetHash("skill-1-race")
	const workers = 20
	var wg sync.WaitGroup
	bodies := make([][]byte, workers)
	replays := make([]bool, workers)
	errs := make([]error, workers)
	start := make(chan struct{})
	for i := 0; i < workers; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			<-start
			bodies[i], replays[i], errs[i] = ts.UpgradeSkillIdem(ctx, uid, 1, key, hash)
		}(i)
	}
	close(start)
	wg.Wait()

	executed := 0
	for i := range errs {
		if errs[i] != nil {
			t.Fatalf("worker %d 失败：%v", i, errs[i])
		}
		if !replays[i] {
			executed++
		}
		if !bytes.Equal(bodies[i], bodies[0]) {
			t.Errorf("worker %d 的响应与第一次不同：\nfirst=%s\ngot=%s", i, bodies[0], bodies[i])
		}
	}
	if executed != 1 {
		t.Errorf("20 并发同 key 应恰好 1 次执行，实际 %d", executed)
	}
	if got := ts.countFlowsByReason(t, ctx, uid, "skill_upgrade"); got != 1 {
		t.Errorf("skill_upgrade 流水应只 1 条，实际 %d", got)
	}
	var level int
	if err := ts.pool.QueryRow(ctx,
		`SELECT level FROM user_skills WHERE user_id=$1 AND skill_id=1`, uid).Scan(&level); err != nil {
		t.Fatalf("读技能等级失败：%v", err)
	}
	if level != 2 {
		t.Errorf("并发升级后技能应到 2 级，实际 %d", level)
	}
}

func TestUpgradeSkillIdemDifferentKeysExecuteEach(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.exec(t, `UPDATE user_wallets SET coin = 999999999 WHERE user_id = $1`, uid)

	// 两个不同 key（同一技能、同一请求体）：两次合法升级，各执行一次。
	for i := 0; i < 2; i++ {
		_, replayed, err := ts.UpgradeSkillIdem(ctx, uid, 1, assetKey(fmt.Sprintf("up-%d", i)), assetHash("skill-1"))
		if err != nil {
			t.Fatalf("升级 %d 失败：%v", i, err)
		}
		if replayed {
			t.Errorf("不同 key 的第 %d 次升级不该被重放", i)
		}
	}
	var level int
	if err := ts.pool.QueryRow(ctx,
		`SELECT level FROM user_skills WHERE user_id=$1 AND skill_id=1`, uid).Scan(&level); err != nil {
		t.Fatalf("读技能等级失败：%v", err)
	}
	if level != 3 {
		t.Errorf("两次不同 key 升级应到 3 级，实际 %d", level)
	}
}

// TestUpgradeWithoutKeyRepeats 是「旧代码红」的可证伪锚点：不带 key 时，
// 两次调用确实各执行一次（升两级、扣两次）。如果哪天有人误把业务本身
// 改成天然幂等，这条会红，提醒幂等键的语义边界被破坏。
func TestUpgradeWithoutKeyRepeats(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	ts.exec(t, `UPDATE user_wallets SET coin = 999999999 WHERE user_id = $1`, uid)

	if _, err := ts.UpgradeSkill(ctx, uid, 1); err != nil {
		t.Fatalf("首次升级失败：%v", err)
	}
	if _, err := ts.UpgradeSkill(ctx, uid, 1); err != nil {
		t.Fatalf("二次升级失败：%v", err)
	}
	var level int
	if err := ts.pool.QueryRow(ctx,
		`SELECT level FROM user_skills WHERE user_id=$1 AND skill_id=1`, uid).Scan(&level); err != nil {
		t.Fatalf("读技能等级失败：%v", err)
	}
	if level != 3 {
		t.Errorf("不带 key 的两次升级应各执行一次（到 3 级），实际 %d", level)
	}
}

// ---- 洗练宝石 ----

func washGemFixture(t *testing.T, ts *testService, ctx context.Context) (int64, int64) {
	t.Helper()
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"gem": domain.GemShopPrice})
	ts.grant(t, ctx, uid, map[string]int64{"gem_wash_token": 20})
	item := shopItemIDByCode(t, ts, ctx, "shop_gem")
	if _, err := ts.Buy(ctx, uid, item); err != nil {
		t.Fatalf("购买宝石失败：%v", err)
	}
	gems, err := ts.ListGems(ctx, uid)
	if err != nil || len(gems) != 1 {
		t.Fatalf("应正好一颗宝石，实际 %d（err=%v）", len(gems), err)
	}
	return uid, gems[0].ID
}

func TestWashGemIdemReplaySpendsOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid, gemID := washGemFixture(t, ts, ctx)

	key, hash := assetKey("wash"), assetHash("wash-"+fmt.Sprint(gemID))
	body1, replayed1, err := ts.WashGemIdem(ctx, uid, gemID, key, hash)
	if err != nil {
		t.Fatalf("首次洗练失败：%v", err)
	}
	if replayed1 {
		t.Fatal("首次洗练不该是重放")
	}
	body2, replayed2, err := ts.WashGemIdem(ctx, uid, gemID, key, hash)
	if err != nil {
		t.Fatalf("洗练重放失败：%v", err)
	}
	if !replayed2 {
		t.Fatal("同 key 洗练重放应标记 replayed")
	}
	if !bytes.Equal(body1, body2) {
		t.Errorf("洗练重放必须返回第一次的响应字节：\nfirst=%s\nsecond=%s", body1, body2)
	}
	if got := reviveBalanceLike(t, ts, ctx, uid, "gem_wash_token"); got != 19 {
		t.Errorf("洗练券应只扣 1 枚（20→19），实际 %d", got)
	}
}

func TestWashGemIdemConcurrentExactlyOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid, gemID := washGemFixture(t, ts, ctx)

	key, hash := assetKey("wash-race"), assetHash("wash-race-"+fmt.Sprint(gemID))
	const workers = 20
	var wg sync.WaitGroup
	bodies := make([][]byte, workers)
	replays := make([]bool, workers)
	errs := make([]error, workers)
	start := make(chan struct{})
	for i := 0; i < workers; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			<-start
			bodies[i], replays[i], errs[i] = ts.WashGemIdem(ctx, uid, gemID, key, hash)
		}(i)
	}
	close(start)
	wg.Wait()

	executed := 0
	for i := range errs {
		if errs[i] != nil {
			t.Fatalf("worker %d 失败：%v", i, errs[i])
		}
		if !replays[i] {
			executed++
		}
		if !bytes.Equal(bodies[i], bodies[0]) {
			t.Errorf("worker %d 响应与第一次不同", i)
		}
	}
	if executed != 1 {
		t.Errorf("20 并发同 key 洗练应恰好 1 次执行，实际 %d", executed)
	}
	if got := reviveBalanceLike(t, ts, ctx, uid, "gem_wash_token"); got != 19 {
		t.Errorf("并发洗练券应只扣 1 枚，实际 %d", got)
	}
}

// ---- 熔炼技能 ----

func synthFixture(t *testing.T, ts *testService, ctx context.Context) (int64, synthRecipe) {
	t.Helper()
	uid := ts.newUser(t, ctx)
	r := loadSynthRecipe(t, ts, ctx, 31) // A=1,B=2→31
	grantSkill(t, ts, ctx, uid, r.B)     // A=1 新号已有；B=2 补授
	setLevelExp(t, ts, ctx, uid, int64(r.NeedLevel)*100)
	return uid, r
}

func TestSynthesizeSkillsIdemReplayOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid, r := synthFixture(t, ts, ctx)

	key, hash := assetKey("synth"), assetHash(fmt.Sprintf("synth-%d-%d", r.A, r.B))
	body1, replayed1, err := ts.SynthesizeSkillsIdem(ctx, uid, r.A, r.B, key, hash)
	if err != nil {
		t.Fatalf("首次熔炼失败：%v", err)
	}
	if replayed1 {
		t.Fatal("首次熔炼不该是重放")
	}
	body2, replayed2, err := ts.SynthesizeSkillsIdem(ctx, uid, r.A, r.B, key, hash)
	if err != nil {
		// 非幂等实现下第二次会因「材料不足」报错——这正是要堵的缺陷。
		t.Fatalf("熔炼重放不该报错（应返回第一次响应），实际 %v", err)
	}
	if !replayed2 {
		t.Fatal("同 key 熔炼重放应标记 replayed")
	}
	if !bytes.Equal(body1, body2) {
		t.Errorf("熔炼重放必须返回第一次的响应字节：\nfirst=%s\nsecond=%s", body1, body2)
	}
	// 产物只发一次、审计只写一行。
	if !ownsSkill(t, ts, ctx, uid, r.Output) {
		t.Error("产物应已发放")
	}
	if n := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM admin_audit_logs WHERE action='synthesize_skill' AND target=$1`,
		"user#"+itoa(uid)); n != 1 {
		t.Errorf("synthesize_skill 审计应只 1 行，实际 %d", n)
	}
}

func TestSynthesizeSkillsIdemConcurrentExactlyOnce(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	uid, r := synthFixture(t, ts, ctx)

	key, hash := assetKey("synth-race"), assetHash(fmt.Sprintf("synth-race-%d-%d", r.A, r.B))
	const workers = 20
	var wg sync.WaitGroup
	bodies := make([][]byte, workers)
	replays := make([]bool, workers)
	errs := make([]error, workers)
	start := make(chan struct{})
	for i := 0; i < workers; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			<-start
			bodies[i], replays[i], errs[i] = ts.SynthesizeSkillsIdem(ctx, uid, r.A, r.B, key, hash)
		}(i)
	}
	close(start)
	wg.Wait()

	executed := 0
	for i := range errs {
		if errs[i] != nil {
			t.Fatalf("worker %d 失败：%v", i, errs[i])
		}
		if !replays[i] {
			executed++
		}
		if !bytes.Equal(bodies[i], bodies[0]) {
			t.Errorf("worker %d 响应与第一次不同", i)
		}
	}
	if executed != 1 {
		t.Errorf("20 并发同 key 熔炼应恰好 1 次执行，实际 %d", executed)
	}
	if n := ts.scalar(t, ctx,
		`SELECT COUNT(*) FROM admin_audit_logs WHERE action='synthesize_skill' AND target=$1`,
		"user#"+itoa(uid)); n != 1 {
		t.Errorf("并发熔炼审计应只 1 行，实际 %d", n)
	}
}
