// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// admin 改技能配置**不会**让整局重算失配（2026-10-15）。
//
// # 这条测试是为了把一个**错误的担心**变成可执行的事实
//
// 接线时我提出过这样一个风险：
// 「admin 有 `PUT /admin/skills/:id` 能改技能数值，客户端从 `/api/v1/config`
// 拿数据且有 HTTP 缓存；admin 在一局战斗进行中改技能，客户端可能用旧值、
// 服务端用新值，重算就会失配 —— 于是误拒诚实玩家。」
//
// **那个担心是错的。** 三条实测证据：
//
//  1. `AdminUpdateSkill`（stats.go）只 `UPDATE skills SET ...`，
//     写的是 **DB 行**，不碰 `domain.SeedSkills`（进程内静态表）。
//  2. `/api/v1/config` 出的是 `staticConfig()`，而它用
//     `domain.ScaleAllSkills()` / `ScaleAllEnemies()` —— **同一份静态表**。
//     所以 admin 改 DB **根本不会改变 `/config` 的输出**。
//  3. 战斗路径 `loadSkillsRows` 从 DB 只取
//     `(id, name, family, element, kind, level, slot)` ——
//     **不取任何战斗数值**（base_damage / heat_cost / cooldown 都不取）。
//     而重放里 `EquippedFromSnapshot` 只用快照的 `ID`/`Slot`/`Level`，
//     其余（Name/Element/Kind/BaseDamage/…）全部取自静态表的 `def`。
//
// 也就是说快照里的 `name`/`family`/`element`/`kind` 对重算是**装饰性的**，
// DB 与静态表在战斗路径上**根本没有交集**。
//
// # 为什么要写成测试而不是删掉那句提醒
//
// 「读代码看着像没问题」在本项目已经被证伪过多次。
// 与其留一条注释说「应该不会」，不如让这条测试在未来任何人
// 把某条战斗路径改成读 DB 时**立刻变红**。

import (
	"context"
	"testing"
)

// TestAdminSkillEditDoesNotAffectRecompute admin 改技能配置后，
// 用**真哈希**的结算仍必须通过。
//
// 它同时覆盖两类编辑：
//   - **战斗数值**（base_damage）—— 它压根没进 DB→战斗的路径，
//     改它对重算零影响；
//   - **装饰字段**（name / element）—— 它们进了 build_snapshot，
//     但重放不读，所以也零影响。
func TestAdminSkillEditDoesNotAffectRecompute(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	useRecomputeMode(t, ts, RecomputeEnforce)
	uid := ts.newUser(t, ctx)
	ts.grant(t, ctx, uid, map[string]int64{"energy": 200})

	// ⚠️ 本用例在**共用库**上改种子技能（1..4 的 name/element/base_damage/heat_cost），
	// 改完必须恢复 —— 否则后续任何依赖技能装饰字段的测试（比如入门包三元素守卫）
	// 会被这里的 corrosion 污染。既有测试曾长期不恢复而无人踩坑，
	// 是因为此前没有测试盯着这些字段；守卫上线后这里就是污染源。
	type skillRow struct {
		name       string
		element    string
		baseDamage int
		heatCost   int
	}
	orig := map[int]skillRow{}
	for id := 1; id <= 4; id++ {
		var r skillRow
		if err := ts.pool.QueryRow(ctx,
			`SELECT name, element, base_damage, heat_cost FROM skills WHERE id = $1`, id).
			Scan(&r.name, &r.element, &r.baseDamage, &r.heatCost); err != nil {
			t.Fatalf("备份技能 %d 失败：%v", id, err)
		}
		orig[id] = r
	}
	t.Cleanup(func() {
		for id, r := range orig {
			_, _ = ts.pool.Exec(ctx,
				`UPDATE skills SET name = $2, element = $3, base_damage = $4, heat_cost = $5 WHERE id = $1`,
				id, r.name, r.element, r.baseDamage, r.heatCost)
		}
	})

	// ⚠️ 必须用**同一个 token** 算两次哈希。
	//
	// `StartBattle` 每局生成一个**新的随机种子**（newBattleSeed 走
	// `random()`），所以两次 realHashSettle 拿的是两局不同的战斗 ——
	// 哈希本来就该不同，拿它们比较只会得到一个恒真的失败。
	// 本测试第一版就是这么写的，红在「改后哈希变了」上，
	// 而真正的原因是我比错了对象。
	tp, err := ts.StartBattle(ctx, uid, 1)
	if err != nil {
		t.Fatalf("开局失败：%v", err)
	}
	picks := loseSettleInput().CardPicks

	before := ts.computedHashFor(t, ctx, uid, 1, picks, tp)

	// admin 改技能（第 23 轮起战斗数值字段已被白名单拒绝 ——
	// 这里只剩 name 可改；本用例的判据「DB 不进战斗路径」由
	// 白名单本身加固，仍保留以防未来有人把 DB 接回战斗路径）
	for _, patch := range []map[string]any{
		{"name": "ADMIN-RENAMED-SKILL"},
	} {
		for id := 1; id <= 4; id++ {
			if _, err := ts.AdminUpdateSkill(ctx, id, patch); err != nil {
				t.Fatalf("admin 改技能 %d（%v）失败：%v", id, patch, err)
			}
		}
	}

	// 同一个 token、同一份选牌，只多了一次 admin 编辑
	after := ts.computedHashFor(t, ctx, uid, 1, picks, tp)

	if before != after {
		t.Errorf("admin 改技能后重算哈希变了：\n  改前 %q\n  改后 %q\n"+
			"DB 里的技能配置**不该**进战斗路径 —— 若本用例变红，"+
			"说明有人把某条战斗路径改成读 DB 了，两端会因此失配。",
			before, after)
	}

	// 带这个哈希的结算必须仍然通过（不该误拒诚实玩家）
	//
	// t224：t126 起哈希相符还会逐项比对战绩，所以上报值必须来自
	// 同一局的重算结果。本用例此前只填了哈希、没填统计，于是在
	// 有库的环境里必然红（本仓库长期无 PG，这个红一直没被发现）。
	in := loseSettleInput()
	in.ReplayHash = after
	in.CardPicks = picks
	fillHonestStats(&in, ts.replayOutcomeFor(t, ctx, uid, 1, picks, tp).Stats)
	if _, err := ts.SettleBattle(ctx, uid, tp.TokenID, in); err != nil {
		t.Errorf("admin 改技能后的结算应照常通过：%v", err)
	}
}

// TestAdminSkillEditDoesNotLeakIntoConfig 与上一条互补：
// 上一条证「战斗路径不读 DB」，这一条证「客户端 /config 只同步 DB 的展示文案
// （#773），战斗数值不随 DB 改动」（版本随展示文案变化，旧版本不再命中 304）。
func TestAdminSkillEditDoesNotLeakIntoConfig(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()

	before := ts.LoadGameConfig(ctx)
	skillBefore := before.Skills[0]
	if skillBefore.ID == 0 {
		t.Skip("config 里没有技能，取不到基线")
	}

	// 同样要恢复（与上一条同理：共用库上改种子必须收拾干净）
	type leakRow struct {
		name       string
		baseDamage int
	}
	orig := map[int]leakRow{}
	for id := 1; id <= 4; id++ {
		var r leakRow
		if err := ts.pool.QueryRow(ctx,
			`SELECT name, base_damage FROM skills WHERE id = $1`, id).
			Scan(&r.name, &r.baseDamage); err != nil {
			t.Fatalf("备份技能 %d 失败：%v", id, err)
		}
		orig[id] = r
	}
	t.Cleanup(func() {
		for id, r := range orig {
			_, _ = ts.pool.Exec(ctx,
				`UPDATE skills SET name = $2, base_damage = $3 WHERE id = $1`,
				id, r.name, r.baseDamage)
		}
	})

	for id := 1; id <= 4; id++ {
		if _, err := ts.AdminUpdateSkill(ctx, id, map[string]any{
			"name": "CONFIG-LEAK-PROBE",
		}); err != nil {
			t.Fatalf("admin 改技能 %d 失败：%v", id, err)
		}
	}

	after := ts.LoadGameConfig(ctx)
	if len(after.Skills) != len(before.Skills) {
		t.Fatalf("config 技能数变了：%d -> %d", len(before.Skills), len(after.Skills))
	}
	skillAfter := after.Skills[0]
	if skillAfter.BaseDamage != skillBefore.BaseDamage {
		t.Errorf("admin 改 DB 后 /config 的 base_damage 变了：%d -> %d\n"+
			"这说明 config 改成读 DB 了 —— 那么 admin 改动会让"+
			"「已缓存旧 config 的客户端」与服务端失配。",
			skillBefore.BaseDamage, skillAfter.BaseDamage)
	}
	if skillAfter.Name != "CONFIG-LEAK-PROBE" {
		t.Errorf("admin 改的技能名应同步到 /config（#773），实际 %q", skillAfter.Name)
	}
	if after.Version == before.Version {
		t.Error("admin 改技能文案后 /config 版本应变化（#773）")
	}
}
