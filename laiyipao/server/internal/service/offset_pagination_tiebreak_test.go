// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"io/fs"
	"path/filepath"
	"regexp"
	"runtime"
	"strconv"
	"strings"
	"testing"
)

// TestOffsetPaginationHasTiebreaker 守住一条已经付出过真实代价的不变式：
// 凡是带 OFFSET 的分页 SQL，ORDER BY 必须以唯一键（某表的 id）收尾做 tie-break。
//
// # 为什么（可证伪的真实缺陷）
//
// PostgreSQL 不保证 ORDER BY 键值相同的行在多次查询间顺序稳定。
// `ORDER BY d.power DESC LIMIT $1 OFFSET $2`（AdminListDefenses，曾位于
// adminapi.go:708）按战力排序，而 power 是离散计算值、大量防线共用同一值。
// 翻页途中只要有一行位置变化（新防线、战力更新、VACUUM 后物理顺序变动），
// OFFSET 窗口就会平移：同一条防线在两页重复出现，另一条被整页漏掉。
// 管理端「共 N 条防线」与能翻到的条数因此对不上 —— 与我方战报列表 R131
// 审计 G3（见 my_battle_history_test.go:108 的 TestMyBattleHistoryCursorNoDupUnderInserts）
// 是同一类错误，那边已用 `created_at DESC, id DESC` 修掉，这里是遗漏。
//
// # 为什么用 AST 静态守卫而不是带库翻页断言
//
// PG 对「相同 ORDER BY 键」的具体返回顺序取决于执行计划与物理布局，
// 带库断言在静态小数据上往往稳定命中同一顺序 → 旧实现偶尔「碰巧通过」，
// 无法确定性证伪。而缺陷的本质是**代码结构缺少 tie-break**，这是静态、
// 确定、必然可判定的：旧代码必然点名 adminapi.go:708，修复后必然通过。
// 与 TestEveryAdminExportChecksRowsErr 同一手法。
//
// # 完备性
//
// 扫 service 包全部生产文件的字符串字面量：含 OFFSET 且同串有 ORDER BY 的，
// 断言 ORDER BY 子句里出现独立 token `id`（大小写不敏感）。动态拼接
// （ORDER BY 与 OFFSET 分属不同字面量，如 AdminListLevels）不在同串，跳过。
// 扫描器至少要看过 8 条带 OFFSET 的查询，否则判定为失灵而非「全部正确」。
func TestOffsetPaginationHasTiebreaker(t *testing.T) {
	_, thisFile, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("runtime.Caller(0) 失败，无法定位 service 包源码目录")
	}
	dir := filepath.Dir(thisFile)

	fset := token.NewFileSet()
	pkgs, err := parser.ParseDir(fset, dir, func(fi fs.FileInfo) bool {
		return strings.HasSuffix(fi.Name(), ".go") && !strings.HasSuffix(fi.Name(), "_test.go")
	}, 0)
	if err != nil {
		t.Fatalf("解析 service 包失败: %v", err)
	}

	idToken := regexp.MustCompile(`(?i)\bid\b`)
	checked := 0
	for _, pkg := range pkgs {
		for _, file := range pkg.Files {
			ast.Inspect(file, func(n ast.Node) bool {
				lit, ok := n.(*ast.BasicLit)
				if !ok || lit.Kind != token.STRING {
					return true
				}
				sql, err := strconv.Unquote(lit.Value)
				if err != nil {
					return true
				}
				upper := strings.ToUpper(sql)
				if !strings.Contains(upper, "OFFSET") {
					return true
				}
				ob := strings.Index(upper, "ORDER BY")
				if ob < 0 {
					return true // ORDER BY 在另一字面量里（动态拼接），跳过
				}
				clause := upper[ob+len("ORDER BY"):]
				// 截到 LIMIT / OFFSET —— tie-break 必须出现在这个区间。
				for _, kw := range []string{" LIMIT", " OFFSET"} {
					if i := strings.Index(clause, kw); i >= 0 {
						clause = clause[:i]
					}
				}
				checked++
				if !idToken.MatchString(clause) {
					pos := fset.Position(lit.Pos())
					t.Errorf("%s:%d: 带 OFFSET 的分页 SQL 其 ORDER BY %q 缺少唯一键 id 作 tie-break —— 相同排序键跨页会重复/漏行",
						filepath.Base(pos.Filename), pos.Line, strings.TrimSpace(clause))
				}
				return true
			})
		}
	}
	if checked < 8 {
		t.Fatalf("只静态判定到 %d 条带 OFFSET 的分页 SQL，扫描器可能失灵（应至少 8 条）", checked)
	}
}

// TestAdminListDefensesSamePowerPaginatesById 是上面静态守卫的带库行为对应物：
// 造 5 条战力完全相同的防线（seedDefense 固定 power=1000），按 limit=2 翻完 3 页，
// 断言 (1) 每条防线恰好出现一次（无重复、无漏行）；(2) 同战力内按 id 降序返回。
//
// 修复前 `ORDER BY d.power DESC`（无 tie-break）：所有 power 相同，PG 对相等键的
// 跨页顺序不作保证 → 翻页重复/漏行随时可能发生，且「同战力按 id 降序」无从谈起。
// 修复后 `ORDER BY d.power DESC, d.id DESC`：顺序被 id 唯一确定，两条断言都成立。
func TestAdminListDefensesSamePowerPaginatesById(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()

	// defenses.owner_id 有唯一约束（一名玩家一条防线），故用 5 个不同 owner；
	// 统一名字前缀让 keyword 过滤只命中本测试插入的这 5 条，隔离其它测试数据。
	const namePrefix = "同战力TIEBREAK防线-"
	for i := 0; i < 5; i++ {
		owner, _ := newGuestUser(t, ts, fmt.Sprintf("tiebreak_owner_%d", i))
		seedDefense(t, ts, owner, fmt.Sprintf("%s%d", namePrefix, i))
	}

	const limit = 2
	seen := make(map[int64]int)
	var order []int64
	var total int64
	for offset := 0; ; offset += limit {
		items, tot, err := ts.AdminListDefenses(ctx, limit, offset, namePrefix, 0, nil)
		if err != nil {
			t.Fatalf("offset=%d 翻页失败：%v", offset, err)
		}
		total = tot
		for _, it := range items {
			seen[it.ID]++
			order = append(order, it.ID)
		}
		if len(items) < limit {
			break
		}
		if offset > 100 {
			t.Fatal("翻页未能终止，怀疑重复行无限返回")
		}
	}

	if total != 5 {
		t.Fatalf("total 应为 5，实际 %d", total)
	}
	if len(order) != 5 {
		t.Fatalf("翻页共应返回 5 条，实际 %d 条：%v", len(order), order)
	}
	for id, n := range seen {
		if n != 1 {
			t.Errorf("防线 id=%d 出现 %d 次（应恰好 1 次）—— 分页重复/漏行：order=%v", id, n, order)
		}
	}
	for i := 1; i < len(order); i++ {
		if order[i] >= order[i-1] {
			t.Errorf("同战力应按 id 降序返回，order=%v（位置 %d: %d→%d 非递减）", order, i, order[i-1], order[i])
			break
		}
	}
}
