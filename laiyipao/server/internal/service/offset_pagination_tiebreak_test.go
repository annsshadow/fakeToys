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

var offsetPaginationIDToken = regexp.MustCompile(`(?i)\bid\b`)

// offsetSQLFinding 描述一条缺唯一键 tie-break 的 OFFSET 分页 SQL。
type offsetSQLFinding struct {
	file   string
	line   int
	clause string
}

// auditOffsetPaginationFile 检查一个 Go 文件里所有 OFFSET 分页 SQL 是否以唯一键 id 收尾做 tie-break。
//
// 覆盖两种写法：
//   - 单个字符串字面量里同时出现 ORDER BY 与 OFFSET（传统写法）；
//   - ORDER BY 与 OFFSET 分属多个字面量、靠 `s += ...` 拼到同一变量（动态拼接盲区）。
//
// mergeFragments=false 时只做第一种（旧守卫的行为），保留在测试里作为「盲区确实存在」的反证。
// 返回 (违规列表, 判定过的分页 SQL 条数)。
func auditOffsetPaginationFile(fset *token.FileSet, file *ast.File, mergeFragments bool) ([]offsetSQLFinding, int) {
	var findings []offsetSQLFinding
	checked := 0

	check := func(sql string, pos token.Pos) {
		upper := strings.ToUpper(sql)
		if !strings.Contains(upper, "OFFSET") {
			return
		}
		ob := strings.Index(upper, "ORDER BY")
		if ob < 0 {
			return
		}
		clause := upper[ob+len("ORDER BY"):]
		for _, kw := range []string{" LIMIT", " OFFSET"} {
			if i := strings.Index(clause, kw); i >= 0 {
				clause = clause[:i]
			}
		}
		checked++
		if !offsetPaginationIDToken.MatchString(clause) {
			p := fset.Position(pos)
			findings = append(findings, offsetSQLFinding{
				file: filepath.Base(p.Filename), line: p.Line, clause: strings.TrimSpace(clause),
			})
		}
	}

	consumed := map[token.Pos]bool{}

	// 动态拼接盲区：把同一变量在单个函数内经 := / += / = 累加的字符串片段
	// 按源码顺序拼成一条「逻辑 SQL」，再跑同一条 tie-break 判定。
	// ast.Inspect 按源码顺序访问，byName 的 append 顺序即拼接顺序，无需额外排序。
	if mergeFragments {
		type frag struct {
			pos token.Pos
			val string
		}
		for _, decl := range file.Decls {
			fn, ok := decl.(*ast.FuncDecl)
			if !ok || fn.Body == nil {
				continue
			}
			byName := map[string][]frag{}
			ast.Inspect(fn.Body, func(n ast.Node) bool {
				as, ok := n.(*ast.AssignStmt)
				if !ok || len(as.Lhs) != 1 {
					return true
				}
				id, ok := as.Lhs[0].(*ast.Ident)
				if !ok {
					return true
				}
				switch as.Tok {
				case token.DEFINE, token.ADD_ASSIGN, token.ASSIGN:
				default:
					return true
				}
				for _, rhs := range as.Rhs {
					ast.Inspect(rhs, func(m ast.Node) bool {
						lit, ok := m.(*ast.BasicLit)
						if !ok || lit.Kind != token.STRING {
							return true
						}
						s, err := strconv.Unquote(lit.Value)
						if err != nil {
							return true
						}
						byName[id.Name] = append(byName[id.Name], frag{lit.Pos(), s})
						return true
					})
				}
				return true
			})
			for _, frags := range byName {
				if len(frags) < 2 {
					continue
				}
				// 仅当该变量确有多个片段（真正动态拼接）时，才把它从单串检查里划走，
				// 避免误伤「单条字面量自足」的分页 SQL（保持原有 checked 计数不变）。
				for _, f := range frags {
					consumed[f.pos] = true
				}
				var sb strings.Builder
				for _, f := range frags {
					sb.WriteString(f.val)
					sb.WriteByte('\n')
				}
				check(sb.String(), frags[0].pos)
			}
		}
	}

	// 单字符串字面量（跳过已被拼接分支消费的，避免重复计数）。
	ast.Inspect(file, func(n ast.Node) bool {
		lit, ok := n.(*ast.BasicLit)
		if !ok || lit.Kind != token.STRING || consumed[lit.Pos()] {
			return true
		}
		sql, err := strconv.Unquote(lit.Value)
		if err != nil {
			return true
		}
		check(sql, lit.Pos())
		return true
	})
	return findings, checked
}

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
// 确定、必然可判定的。与 TestEveryAdminExportChecksRowsErr 同一手法。
//
// # 完备性（R2 补强：覆盖动态拼接盲区）
//
// 原守卫只看「同一字符串字面量同时含 OFFSET 与 ORDER BY」，放过了
// `query += " ORDER BY x"` / `query += " OFFSET $n"` 这种分属多个字面量的拼接。
// 现改为先把同一变量在函数内累加的片段拼成逻辑 SQL 再判定，盲区被覆盖。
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

	checked := 0
	for _, pkg := range pkgs {
		for _, file := range pkg.Files {
			findings, n := auditOffsetPaginationFile(fset, file, true)
			checked += n
			for _, f := range findings {
				t.Errorf("%s:%d: 带 OFFSET 的分页 SQL 其 ORDER BY %q 缺少唯一键 id 作 tie-break —— 相同排序键跨页会重复/漏行",
					f.file, f.line, f.clause)
			}
		}
	}
	if checked < 8 {
		t.Fatalf("只静态判定到 %d 条带 OFFSET 的分页 SQL，扫描器可能失灵（应至少 8 条）", checked)
	}
}

// TestOffsetPaginationGuardDetectsSplitLiteralBlindSpot 是这次补强的可证伪核心。
//
// 构造一段合成源码：ORDER BY `t.chapter`（非唯一键）与 OFFSET 分属两次 `s +=`，
// 拼起来才是一条缺 tie-break 的 OFFSET 分页。旧守卫（mergeFragments=false，
// 只看单字面量）必然判定 0 条 —— 这是「盲区确实存在」的确定性反证；
// 补强后的守卫（mergeFragments=true）必须判定到 1 条并点名 CHAPTER。
// 另附一个唯一键 t.id 的同类拼接，确认补强不会误报。
func TestOffsetPaginationGuardDetectsSplitLiteralBlindSpot(t *testing.T) {
	const badSrc = `package synthetic

import "fmt"

func q(offset int) string {
	s := "SELECT x, y FROM t WHERE 1=1"
	s += " ORDER BY t.chapter"
	s += " LIMIT $1"
	s += fmt.Sprintf(" OFFSET $%d", offset)
	return s
}
`
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "synthetic_split_bad.go", badSrc, 0)
	if err != nil {
		t.Fatalf("解析合成源码失败: %v", err)
	}

	// 反证：旧单字面量逻辑看不到「ORDER BY 与 OFFSET 分属不同字面量」，判定 0 条。
	_, legacyChecked := auditOffsetPaginationFile(fset, file, false)
	if legacyChecked != 0 {
		t.Fatalf("旧单字面量逻辑本应对拼接盲区判定 0 条，实际 %d —— 盲区前提不成立", legacyChecked)
	}

	// 补强后：合并拼接片段，必须抓到缺 tie-break 的 ORDER BY t.chapter。
	findings, checked := auditOffsetPaginationFile(fset, file, true)
	if checked == 0 {
		t.Fatal("合并拼接后仍未判定到 OFFSET 分页 SQL —— 守卫没有覆盖盲区")
	}
	caught := false
	for _, f := range findings {
		if strings.Contains(f.clause, "CHAPTER") {
			caught = true
		}
	}
	if !caught {
		t.Fatalf("拼接盲区里非唯一键 ORDER BY t.chapter 未被抓到：findings=%+v", findings)
	}

	// 唯一键的同类拼接不得误报。
	const goodSrc = `package synthetic

func q() string {
	s := "SELECT x FROM t WHERE 1=1"
	s += " ORDER BY t.id DESC"
	s += " LIMIT $1"
	s += " OFFSET $2"
	return s
}
`
	gset := token.NewFileSet()
	gfile, err := parser.ParseFile(gset, "synthetic_split_good.go", goodSrc, 0)
	if err != nil {
		t.Fatalf("解析合成源码失败: %v", err)
	}
	gfindings, gchecked := auditOffsetPaginationFile(gset, gfile, true)
	if gchecked == 0 {
		t.Fatal("唯一键拼接场景未被判定为分页 SQL")
	}
	if len(gfindings) != 0 {
		t.Fatalf("唯一键 ORDER BY t.id DESC 被误报：%v", gfindings)
	}
}

// TestAdminListDefensesSamePowerPaginatesById 是静态守卫的带库行为对应物：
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
