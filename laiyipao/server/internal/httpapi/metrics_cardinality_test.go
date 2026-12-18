// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// P2-4：/metrics 的基数守卫。
//
// 本仓的 /metrics 是手写 Prometheus 文本（metrics.go），不走 OTel SDK，
// 所以拿不到 OTel 的运行时上限。这里落两道本仓能跑、且都带注入反证的检查：
//
//  1. 静态（go/ast）：所有构造 label 的地方，label 值的来源必须能静态判定有界。
//     禁止客户端可控原始串（r.Params / c.Params / URL.Path / c.Path / Host /
//     Hostname / Header / Get）与 uid / user_id / session_id / trace_id /
//     request_id 这类无界字段；有限集（身份类、状态段）由「range 一个字面量切片」
//     这一形状自动认出来。确有上界的例外进 boundedLabelReason。
//  2. 动态：真的记 N 条访问，渲染 /metrics，数时间序列条数并卡上限
//     metricsSeriesLimit（2000，对齐 OTel 默认每 metric stream 上限，t322 取证）。
//     另一支把无界 label 注入快照，断言该上限判据确实会被击穿。

import (
	"fmt"
	"go/ast"
	"go/format"
	"go/parser"
	"go/token"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/laiyipao/server/internal/service"
)

// ─────────────────────────── 检查 1：静态 ───────────────────────────

// metricsSeriesLimit 是 /metrics 的时间序列上限。
//
// 出处：OpenTelemetry 规范对每个 metric stream 的默认上限是 2000（t322 的取证
// 笔记引用了这一默认值）。与 OTel 对齐而不是自造一个数：我们虽然不是 OTel
// SDK，但同一个阈值让「多少算多」在跨项目讨论时有共同口径。
const metricsSeriesLimit = 2000

// labelSite 是一处 label 构造点。
type labelSite struct {
	file   string
	line   int
	label  string
	source string
}

// labelFinding 是一处判定为「来源无界」的构造点。
type labelFinding struct {
	site   labelSite
	reason string
}

// boundedLabelReason 是「确有上界」的例外白名单。
//
// 键是 (文件名, 实参源码)。每一条都必须写出上界从哪来，不许写「可接受风险」。
var boundedLabelReason = map[[2]string]string{
	{"metrics.go", "e.UserID"}: "值只来自 accessAgg 的 top-N：snapshot 只留前 10，且 errByUID 的键数上限是 accessErrTopCap=256 ⇒ 序列数上限 10；它是运维必需的「谁在被打/谁在刷」信号，基数由这两道上限而不是输入决定",
}

// forbiddenSelector 是客户端可控来源的方法/字段名。
var forbiddenSelector = map[string]string{
	"Params":   "路径参数原值",
	"Path":     "原始 URL 路径",
	"Host":     "Host 头",
	"Hostname": "Host 头",
	"Header":   "请求头",
	"Get":      "请求头/上下文原值",
}

// highCardinalityName 判断一个标识符是不是无界身份字段。
func highCardinalityName(name string) bool {
	switch strings.ToLower(name) {
	case "uid", "userid", "user_id", "sessionid", "session_id",
		"traceid", "trace_id", "requestid", "request_id", "reqid", "req_id":
		return true
	}
	return false
}

// exprText 把 AST 节点还原成一行源码，用于报错与白名单键。
func exprText(fset *token.FileSet, node ast.Node) string {
	var b strings.Builder
	if err := format.Node(&b, fset, node); err != nil {
		return "<无法打印>"
	}
	return strings.Join(strings.Fields(b.String()), " ")
}

// scanLabelSources 扫描一份源码：返回 (label 构造点, 违规点)。
//
// 能识别的三形：格式化字符串里的 label 集（fmt.Fprintf/Sprintf）、
// prometheus.Labels 复合字面量、WithLabelValues 实参。
func scanLabelSources(file string, src []byte) ([]labelSite, []labelFinding) {
	fset := token.NewFileSet()
	parsed, err := parser.ParseFile(fset, file, src, 0)
	if err != nil {
		return nil, []labelFinding{{site: labelSite{file: file}, reason: "解析失败: " + err.Error()}}
	}
	var sites []labelSite
	var findings []labelFinding
	record := func(site labelSite, arg ast.Expr, fn *ast.FuncDecl) {
		sites = append(sites, site)
		if reason := classifyLabelArg(fn, arg); reason != "" {
			if _, ok := boundedLabelReason[[2]string{filepath.Base(file), site.source}]; ok {
				return
			}
			findings = append(findings, labelFinding{site: site, reason: reason})
		}
	}

	for _, decl := range parsed.Decls {
		fn, ok := decl.(*ast.FuncDecl)
		if !ok || fn.Body == nil {
			continue
		}
		ast.Inspect(fn.Body, func(n ast.Node) bool {
			switch node := n.(type) {
			case *ast.CallExpr:
				if formatIndex, ok := fmtFormatIndex(node); ok && len(node.Args) > formatIndex {
					format, ok := stringLiteral(node.Args[formatIndex])
					if !ok {
						return true
					}
					for _, verb := range labelVerbs(format) {
						argIndex := formatIndex + 1 + verb.argIndex
						// 只认「有名有姓」的 label：JSON 详情串（`{"slots":[%s]}`、
						// `{"a":%d}`）同样带花括号与 % 动词，但它们没有 `name=`，
						// 不是 Prometheus label 集，不能被当成指标面。
						if !verb.inLabel || verb.label == "" || argIndex >= len(node.Args) {
							continue
						}
						record(labelSite{
							file:   file,
							line:   fset.Position(node.Pos()).Line,
							label:  verb.label,
							source: exprText(fset, node.Args[argIndex]),
						}, node.Args[argIndex], fn)
					}
				}
				if isWithLabelValues(node) {
					for i, arg := range node.Args {
						record(labelSite{
							file:   file,
							line:   fset.Position(node.Pos()).Line,
							label:  strconv.Itoa(i),
							source: exprText(fset, arg),
						}, arg, fn)
					}
				}
			case *ast.CompositeLit:
				if !isPrometheusLabels(node) {
					return true
				}
				for _, elt := range node.Elts {
					kv, ok := elt.(*ast.KeyValueExpr)
					if !ok {
						continue
					}
					name, _ := stringLiteral(kv.Key)
					record(labelSite{
						file:   file,
						line:   fset.Position(kv.Pos()).Line,
						label:  name,
						source: exprText(fset, kv.Value),
					}, kv.Value, fn)
				}
			}
			return true
		})
	}
	return sites, findings
}

type labelVerb struct {
	argIndex int
	inLabel  bool
	label    string
}

// labelVerbs 解析格式化字符串：第 n 个（非 %% 的）% 动词用第 n 个实参，
// 并标出它是否落在 {...} label 集里、属于哪个 label 名。
func labelVerbs(format string) []labelVerb {
	var verbs []labelVerb
	inLabel := false
	label := ""
	for i := 0; i < len(format); i++ {
		switch format[i] {
		case '{':
			inLabel = true
			label = ""
		case '}':
			inLabel = false
			label = ""
		case ',':
			if inLabel {
				label = ""
			}
		case '=':
			if inLabel {
				label = lastIdentifier(format[:i])
			}
		case '%':
			if i+1 >= len(format) {
				continue
			}
			j := i + 1
			if format[j] == '%' {
				i = j
				continue
			}
			for j < len(format) && strings.ContainsRune("+-# 0123456789.", rune(format[j])) {
				j++
			}
			if j < len(format) {
				verbs = append(verbs, labelVerb{argIndex: len(verbs), inLabel: inLabel, label: label})
				i = j
			}
		}
	}
	return verbs
}

// lastIdentifier 取一段文本末尾的标识符（`user="user#` → `user`）。
func lastIdentifier(text string) string {
	end := len(text)
	start := end
	for start > 0 && (isIdentByte(text[start-1])) {
		start--
	}
	return text[start:end]
}

func isIdentByte(b byte) bool {
	return b == '_' || b >= '0' && b <= '9' || b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z'
}

// fmtFormatIndex 返回格式化函数里格式串的位置：Fprintf 的第一个参数是
// io.Writer，格式串在第 2 位；Sprintf / Printf 的格式串在第 1 位。
func fmtFormatIndex(call *ast.CallExpr) (int, bool) {
	sel, ok := call.Fun.(*ast.SelectorExpr)
	if !ok {
		return 0, false
	}
	pkg, ok := sel.X.(*ast.Ident)
	if !ok || pkg.Name != "fmt" {
		return 0, false
	}
	switch sel.Sel.Name {
	case "Fprintf":
		return 1, true
	case "Sprintf", "Printf":
		return 0, true
	}
	return 0, false
}

func isWithLabelValues(call *ast.CallExpr) bool {
	sel, ok := call.Fun.(*ast.SelectorExpr)
	return ok && sel.Sel.Name == "WithLabelValues"
}

func isPrometheusLabels(lit *ast.CompositeLit) bool {
	sel, ok := lit.Type.(*ast.SelectorExpr)
	if !ok {
		return false
	}
	pkg, ok := sel.X.(*ast.Ident)
	return ok && pkg.Name == "prometheus" && sel.Sel.Name == "Labels"
}

func stringLiteral(node ast.Expr) (string, bool) {
	lit, ok := node.(*ast.BasicLit)
	if !ok || lit.Kind != token.STRING {
		return "", false
	}
	value, err := strconv.Unquote(lit.Value)
	return value, err == nil
}

// classifyLabelArg 判定一个 label 实参的来源；返回空串表示「有界」。
func classifyLabelArg(fn *ast.FuncDecl, arg ast.Expr) string {
	for _, sel := range selectorNames(arg) {
		if what, bad := forbiddenSelector[sel]; bad {
			return "客户端可控来源 " + sel + "（" + what + "）"
		}
	}
	for _, name := range identifierNames(arg) {
		if highCardinalityName(name) {
			return "无界身份字段 " + name
		}
	}
	if isBoundedLiteral(arg) {
		return ""
	}
	if id, ok := arg.(*ast.Ident); ok {
		if rangeOverLiteralSet(fn, id.Name) || assignedLiteral(fn, id.Name) {
			return ""
		}
	}
	return "无法静态判定上界"
}

// selectorNames 收集表达式里所有选择器的字段/方法名。
func selectorNames(node ast.Node) []string {
	var names []string
	ast.Inspect(node, func(n ast.Node) bool {
		if sel, ok := n.(*ast.SelectorExpr); ok {
			names = append(names, sel.Sel.Name)
		}
		return true
	})
	return names
}

// identifierNames 收集表达式里所有的裸标识符名。
func identifierNames(node ast.Node) []string {
	var names []string
	ast.Inspect(node, func(n ast.Node) bool {
		if id, ok := n.(*ast.Ident); ok {
			names = append(names, id.Name)
		}
		return true
	})
	return names
}

// isBoundedLiteral：字符串字面量，或由字面量组成的复合字面量。
func isBoundedLiteral(node ast.Expr) bool {
	switch n := node.(type) {
	case *ast.BasicLit:
		return n.Kind == token.STRING || n.Kind == token.INT
	case *ast.CompositeLit:
		for _, elt := range n.Elts {
			if !isBoundedLiteral(elt) {
				return false
			}
		}
		return true
	}
	return false
}

// rangeOverLiteralSet：`for _, x := range []string{...}` 里的 x。
func rangeOverLiteralSet(fn *ast.FuncDecl, name string) bool {
	found := false
	ast.Inspect(fn.Body, func(n ast.Node) bool {
		rng, ok := n.(*ast.RangeStmt)
		if !ok {
			return true
		}
		value, ok := rng.Value.(*ast.Ident)
		if !ok || value.Name != name {
			return true
		}
		if isBoundedLiteral(rng.X) {
			found = true
		}
		return true
	})
	return found
}

// assignedLiteral：`x := "..."` 这种同函数内的字面量赋值。
func assignedLiteral(fn *ast.FuncDecl, name string) bool {
	found := false
	ast.Inspect(fn.Body, func(n ast.Node) bool {
		assign, ok := n.(*ast.AssignStmt)
		if !ok {
			return true
		}
		for i, lhs := range assign.Lhs {
			id, ok := lhs.(*ast.Ident)
			if !ok || id.Name != name || i >= len(assign.Rhs) {
				continue
			}
			if isBoundedLiteral(assign.Rhs[i]) {
				found = true
			}
		}
		return true
	})
	return found
}

// productSources 读 internal/ 下所有非测试 Go 文件。
func productSources(t *testing.T) map[string][]byte {
	t.Helper()
	root := filepath.Join("..")
	sources := map[string][]byte{}
	err := filepath.WalkDir(root, func(path string, entry os.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if entry.IsDir() || !strings.HasSuffix(path, ".go") || strings.HasSuffix(path, "_test.go") {
			return nil
		}
		data, readErr := os.ReadFile(path)
		if readErr != nil {
			return readErr
		}
		sources[path] = data
		return nil
	})
	if err != nil {
		t.Fatalf("遍历 internal/: %v", err)
	}
	return sources
}

func TestMetricsLabelsHaveBoundedSources(t *testing.T) {
	var sites []labelSite
	var findings []labelFinding
	for file, src := range productSources(t) {
		s, f := scanLabelSources(file, src)
		sites = append(sites, s...)
		findings = append(findings, f...)
	}

	// 自证不是空扫：至少扫到 metrics.go 的 identity/status/user 三处 label。
	if len(sites) < 3 {
		t.Fatalf("只扫到 %d 处 label 构造 ⇒ 扫描器失效，守卫在空转", len(sites))
	}
	var names []string
	for _, site := range sites {
		names = append(names, site.label+":"+site.source)
	}
	t.Logf("扫到 %d 处 label 构造：%s", len(sites), strings.Join(names, ", "))

	if len(findings) > 0 {
		var lines []string
		for _, finding := range findings {
			lines = append(lines, fmt.Sprintf(
				"%s:%d label %q 来源 %q：%s",
				finding.site.file, finding.site.line, finding.site.label,
				finding.site.source, finding.reason,
			))
		}
		t.Fatalf("%d 处 label 来源无界：\n%s", len(findings), strings.Join(lines, "\n"))
	}
}

func TestMetricsLabelScannerCatchesHighCardinalityInjection(t *testing.T) {
	// 注入形状就是派单里点名的那一句（本仓没有 prometheus 依赖，
	// 所以只解析 AST、不编译）。
	src := []byte(`package injected

import (
	"strconv"

	"github.com/prometheus/client_golang/prometheus"
)

func bad(uid int) prometheus.Labels {
	return prometheus.Labels{"user_id": strconv.Itoa(uid)}
}
`)
	sites, findings := scanLabelSources("injected.go", src)
	if len(sites) != 1 || len(findings) != 1 {
		t.Fatalf("注入高基数 label 后应恰好 1 处构造 / 1 处违规，实际 %d / %d：%v",
			len(sites), len(findings), findings)
	}
	t.Logf("注入源判为 1 处违规：%s:%d label %q 来源 %q：%s",
		findings[0].site.file, findings[0].site.line, findings[0].site.label,
		findings[0].site.source, findings[0].reason)
	if !strings.Contains(findings[0].reason, "user_id") &&
		!strings.Contains(findings[0].reason, "uid") {
		t.Fatalf("违规理由没有点名注入的字段：%v", findings[0])
	}
}

// ─────────────────────────── 检查 2：动态 ───────────────────────────

// countSeries 数 Prometheus 文本里的时间序列（非空、非 # 注释的样本行）。
func countSeries(text string) int {
	n := 0
	for line := range strings.SplitSeq(text, "\n") {
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		n++
	}
	return n
}

func emptyMetricsArgs() (service.CacheStats, service.PoolStats, service.SettleStats) {
	return service.CacheStats{}, service.PoolStats{}, service.SettleStats{}
}

func TestMetricsSeriesStayUnderLimit(t *testing.T) {
	// 高基数输入：5000 个不同 uid + 轮转身份与状态段。
	agg := newAccessAgg()
	identities := []string{"anon", "bad_token", "user", "admin"}
	for i := 0; i < 5000; i++ {
		agg.recordAccess(identities[i%len(identities)], 200+(i%5)*100, int64(i+1))
	}
	st, ps, ss := emptyMetricsArgs()
	out := renderMetrics(st, ps, ss, agg.snapshot())

	if n := countSeries(out); n > metricsSeriesLimit {
		t.Fatalf("序列数 %d 超过上限 %d：\n%s", n, metricsSeriesLimit, out)
	} else {
		t.Logf("5000 次不同 uid 访问后序列数 %d（上限 %d）", n, metricsSeriesLimit)
	}

	// 注入反证：无界 user label 一旦进输出，同一判据必须当场击穿。
	injected := accessAggSnapshot{
		Counts: map[string]map[string]int64{},
		TopErr: make([]accessErrEntry, metricsSeriesLimit+1),
	}
	for i := range injected.TopErr {
		injected.TopErr[i] = accessErrEntry{UserID: int64(i), Errors: 1}
	}
	injectedOut := renderMetrics(st, ps, ss, injected)
	if n := countSeries(injectedOut); n <= metricsSeriesLimit {
		t.Fatalf("注入 %d 条 user 序列后读数仍 %d ⇒ 上限断言没有牙",
			metricsSeriesLimit+1, n)
	} else {
		t.Logf("注入 %d 条 user 序列后序列数 %d（上限 %d）",
			metricsSeriesLimit+1, n, metricsSeriesLimit)
	}
}
