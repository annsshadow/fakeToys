// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"go/ast"
	"go/parser"
	"go/token"
	"testing"
)

// t538 性能 round3 #5：升级技能的响应要同时给 power_before / power_after。
//
// 旧实现为算这两个数各 LoadMeProfile 一次（共两次六表查询）。优化后只允许
// 一次：升级前快照 + 纯函数覆盖单个 level 得到 afterPower。本守卫钉住
// 「同一请求只加载一次构筑」，回退到两次加载会立刻变红。
func TestUpgradeSkillLoadsBuildOnce(t *testing.T) {
	fset := token.NewFileSet()
	f, err := parser.ParseFile(fset, "routes.go", nil, 0)
	if err != nil {
		t.Fatalf("解析 routes.go 失败: %v", err)
	}
	var fn *ast.FuncDecl
	for _, d := range f.Decls {
		if fd, ok := d.(*ast.FuncDecl); ok && fd.Name.Name == "upgradeSkill" {
			fn = fd
			break
		}
	}
	if fn == nil || fn.Body == nil {
		t.Fatal("routes.go 中找不到 upgradeSkill 函数体")
	}
	calls := 0
	ast.Inspect(fn.Body, func(n ast.Node) bool {
		call, ok := n.(*ast.CallExpr)
		if !ok {
			return true
		}
		if sel, ok := call.Fun.(*ast.SelectorExpr); ok && sel.Sel.Name == "LoadMeProfile" {
			calls++
		}
		return true
	})
	if calls != 1 {
		t.Fatalf("upgradeSkill 内 LoadMeProfile 调用次数应为 1，实际 %d —— 回退到两次完整构筑加载", calls)
	}
}
