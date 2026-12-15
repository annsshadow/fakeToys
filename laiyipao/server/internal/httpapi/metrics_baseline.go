// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// C11：可观测性基线与告警判据。独立文件，不接任何业务写路径，不改业务语义。
//
// 纪律（"不伪造监控数据"）：本文件只提供**判据**——阈值常量、告警状态机、慢 SQL
// LIMIT 审计器。它不生成、不编造任何观测样本；所有读数必须由调用方从真实来源
// （run record / service.SettleStats / 连接池统计）传入。缺样本时状态一律
// insufficient_data，绝不降级为 ok——把"没采集到"报成"健康"就是伪造。
//
// 阈值取真实配置量级（config.Load 的默认值口径）：
//   - p95 预算 500ms：与 SettleSlowMs（SETTLE_SLOW_MS 默认 500）同量级；
//   - 失败率 5%：即时告警触发线；
//   - 慢 SQL 阈值 500ms：与 SettleSlowMs 一致；
//   - 池占用 90%：接近 DBAcquireTimeout 饱和前的预警线。

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"

	"github.com/laiyipao/server/internal/service"
)

const (
	// BaselineP95BudgetMs 是 run record 端到端 p95 的告警预算（毫秒）。
	BaselineP95BudgetMs int64 = 500
	// BaselineFailureRateBudget 是失败率告警线（0.05 = 5%）。
	BaselineFailureRateBudget float64 = 0.05
	// BaselineSlowSQLMs 是慢 SQL 阈值（毫秒），与 SettleSlowMs 默认口径一致。
	BaselineSlowSQLMs int64 = 500
	// BaselinePoolBusyBudget 是连接池占用率的告警线（0.90 = 90%）。
	BaselinePoolBusyBudget float64 = 0.90
	// Baseline5xxRateBudget 是 HTTP 5xx 比率告警线（0.05 = 5%）。
	// 独立成项：failure_rate 来自 run record（客户端重试后口径），5xx_rate 是
	// 服务端响应码口径，两者不互相替代；探针可直接按 service 指标映射。
	Baseline5xxRateBudget float64 = 0.05
)

// alertState 是告警状态的**封闭集合**，避免用自由文本表达健康度。
type alertState string

const (
	alertOK               alertState = "ok"
	alertBreach           alertState = "breach"
	alertInsufficientData alertState = "insufficient_data"
)

// baselineInput 汇聚真实观测样本；nil 指针表示该维度没有采集到数据。
type baselineInput struct {
	RunP95Ms    *int64
	FailureRate *float64
	// HTTP5xxRate 是服务端 5xx 占总请求比率（无样本时为 nil）。
	HTTP5xxRate *float64
	PoolBusyPct *float64
	SettleStats service.SettleStats
	SettleOK    bool // 是否真的取到了结算统计（service 不可用时为 false）
}

// baselineAlert 是一条告警判据的评估结果。
type baselineAlert struct {
	Name  string     `json:"name"`
	State alertState `json:"state"`
	// Observed 是原始观测值（格式化串），无样本时为空——不编造数字。
	Observed string `json:"observed,omitempty"`
	Budget   string `json:"budget"`
}

// evaluateBaselineAlerts 把真实样本逐项对阈值归类。
// 零样本/缺样本 → insufficient_data；在预算内 → ok；超预算 → breach。
func evaluateBaselineAlerts(in baselineInput) []baselineAlert {
	out := make([]baselineAlert, 0, 4)

	// p95：只在有样本时判；无 run record 不伪造 0ms 的"健康"。
	out = append(out, evalNumericAlert("run_p95", intToFloatPtr(in.RunP95Ms),
		float64(BaselineP95BudgetMs), fmt.Sprintf("<=%dms", BaselineP95BudgetMs)))
	out = append(out, evalNumericAlert("failure_rate", in.FailureRate,
		BaselineFailureRateBudget, fmt.Sprintf("<=%.0f%%", BaselineFailureRateBudget*100)))
	out = append(out, evalNumericAlert("http_5xx_rate", in.HTTP5xxRate,
		Baseline5xxRateBudget, fmt.Sprintf("<=%.0f%%", Baseline5xxRateBudget*100)))
	out = append(out, evalNumericAlert("db_pool_busy", in.PoolBusyPct,
		BaselinePoolBusyBudget, fmt.Sprintf("<=%.0f%%", BaselinePoolBusyBudget*100)))

	// settle_slow：用 service 真实统计，Slow/Total 为慢结算率。
	if !in.SettleOK || in.SettleStats.Total == 0 {
		out = append(out, baselineAlert{Name: "settle_slow", State: alertInsufficientData, Budget: "<=5%"})
	} else {
		rate := float64(in.SettleStats.Slow) / float64(in.SettleStats.Total)
		st := alertOK
		if rate > BaselineFailureRateBudget {
			st = alertBreach
		}
		out = append(out, baselineAlert{
			Name: "settle_slow", State: st,
			Observed: fmt.Sprintf("%.2f%%", rate*100), Budget: "<=5%",
		})
	}
	return out
}

// intToFloatPtr 把 *int64 观测值转成 *float64；nil 保持 nil（缺样本）。
func intToFloatPtr(v *int64) *float64 {
	if v == nil {
		return nil
	}
	f := float64(*v)
	return &f
}

// evalNumericAlert 对单个可空样本归类；obs==nil → insufficient_data。
func evalNumericAlert(name string, obs *float64, budget float64, budgetText string) baselineAlert {
	a := baselineAlert{Name: name, Budget: budgetText}
	if obs == nil {
		a.State = alertInsufficientData
		return a
	}
	a.Observed = fmt.Sprintf("%.4g", *obs)
	a.State = alertOK
	if *obs > budget {
		a.State = alertBreach
	}
	return a
}

// slowSQLReport 是"慢 SQL 有无 LIMIT"的审计产物（清单，不是运行时数据）。
type slowSQLReport struct {
	SourceDir        string   `json:"source_dir"`
	ScannedQueries   int      `json:"scanned_queries"`
	Bounded          []string `json:"bounded"`
	Unbounded        []string `json:"unbounded"`
	AlertThresholdMs int64    `json:"alert_threshold_ms"`
	// SlowSQLTopN 是按"未 LIMIT 优先、出现次数降序、文本字典序"排序的 Top N
	// 清单用例；仅作修复范式样例，不代表已全量修复 617 处历史欠账。
	SlowSQLTopN []slowSQLCase `json:"slow_sql_top_n,omitempty"`
}

// slowSQLCase 是一条待修复的查询用例（清单，不含真值）。
type slowSQLCase struct {
	Query    string `json:"query"`
	HasLimit bool   `json:"has_limit"`
	Count    int    `json:"count"`
}

// slowSQLTopN 从审计结果里归纳 Top N 用例，供"清单 + Top N 修复"落地。
// 排序键：未 LIMIT 优先（更该先修）→ 出现次数降序 → 查询文本字典序（稳定）。
func slowSQLTopN(r slowSQLReport, n int) []slowSQLCase {
	if n <= 0 {
		return nil
	}
	cases := make([]slowSQLCase, 0, len(r.Bounded)+len(r.Unbounded))
	for _, q := range r.Unbounded {
		cases = append(cases, slowSQLCase{Query: q, HasLimit: false, Count: 1})
	}
	for _, q := range r.Bounded {
		cases = append(cases, slowSQLCase{Query: q, HasLimit: true, Count: 1})
	}
	sort.SliceStable(cases, func(i, j int) bool {
		if cases[i].HasLimit != cases[j].HasLimit {
			return !cases[i].HasLimit // 无 LIMIT 的排前面
		}
		if cases[i].Count != cases[j].Count {
			return cases[i].Count > cases[j].Count
		}
		return cases[i].Query < cases[j].Query
	})
	if len(cases) > n {
		cases = cases[:n]
	}
	return cases
}

var (
	selectFromRe = regexp.MustCompile(`(?is)\bselect\b.*?\bfrom\b`)
	limitRe      = regexp.MustCompile(`(?i)\blimit\b`)
)

// auditSlowSQLLimit 扫描目录里的 .go 源码，抽取看起来是 SQL 的字符串字面量，
// 分类为有/无 LIMIT。输出供人工与 CI 比对，阈值引用统一常量 BaselineSlowSQLMs。
func auditSlowSQLLimit(sourceDir string, extra ...string) slowSQLReport {
	r := slowSQLReport{
		SourceDir:        sourceDir,
		Bounded:          []string{},
		Unbounded:        []string{},
		AlertThresholdMs: BaselineSlowSQLMs,
	}
	seen := map[string]bool{}
	candidate := func(s string) {
		s = strings.TrimSpace(s)
		if s == "" || seen[s] || !selectFromRe.MatchString(s) {
			return
		}
		seen[s] = true
		r.ScannedQueries++
		if limitRe.MatchString(s) {
			r.Bounded = append(r.Bounded, s)
		} else {
			r.Unbounded = append(r.Unbounded, s)
		}
	}
	// 显式样本优先（单测/调用方注入的真实 SQL 字面量）。
	for _, s := range extra {
		candidate(s)
	}
	// 再扫描目录里的 .go 文件（const/var 字符串）。
	_ = filepath.Walk(sourceDir, func(path string, info os.FileInfo, err error) error {
		if err != nil || info == nil || info.IsDir() || !strings.HasSuffix(path, ".go") {
			return nil
		}
		b, e := os.ReadFile(path)
		if e != nil {
			return nil
		}
		for _, lit := range goStringLiterals(string(b)) {
			candidate(lit)
		}
		return nil
	})
	return r
}

// goStringLiterals 极简抽取双引号/反引号字符串（够用于审计 SQL 字面量）。
func goStringLiterals(src string) []string {
	var out []string
	for i := 0; i < len(src); {
		if src[i] == '"' || src[i] == '`' {
			q := src[i]
			j := i + 1
			for j < len(src) {
				if src[j] == '\\' && q == '"' {
					j += 2
					continue
				}
				if src[j] == q {
					break
				}
				j++
			}
			if j < len(src) {
				out = append(out, src[i+1:j])
			}
			i = j + 1
			continue
		}
		i++
	}
	return out
}

// ---------- 导出出口（C18-S1） ----------
//
// 上面是进程内判据；cmd/alertcheck 这类离线工具在别的包里，必须经由导出
// 类型复用同一套阈值与状态机。绝不在 CLI 里复制阈值：复制一次就会漂移一次。
// 导出层只做映射，不改变任何评估语义。

// BaselineState 是告警状态的导出字符串形式（与内部 alertState 一一对应）。
type BaselineState string

const (
	// BaselineOK 表示该维度有样本且在预算内。
	BaselineOK BaselineState = "ok"
	// BaselineBreach 表示该维度有样本且超预算。
	BaselineBreach BaselineState = "breach"
	// BaselineInsufficientData 表示该维度没有样本，健康度未知（绝不降级为 ok）。
	BaselineInsufficientData BaselineState = "insufficient_data"
)

// BaselineSample 是离线评估的输入样本。nil 指针 = 该维度没有采集到样本，
// 对应结果必为 insufficient_data；调用方不得为了"跑通"补零。
type BaselineSample struct {
	RunP95Ms    *int64
	FailureRate *float64
	HTTP5xxRate *float64
	PoolBusyPct *float64
	// SettleTotal / SettleSlow 必须同时给；只给一半视为没有结算样本。
	// Total 为 0 时同样按缺样本处理（没有结算发生，慢结算率无定义）。
	SettleTotal *int64
	SettleSlow  *int64
}

// BaselineAlertResult 是单个维度的评估结果（JSON 友好，供 CLI 打印）。
type BaselineAlertResult struct {
	Name     string        `json:"name"`
	State    BaselineState `json:"state"`
	Observed string        `json:"observed,omitempty"`
	Budget   string        `json:"budget"`
}

// EvaluateBaselineAlerts 是 evaluateBaselineAlerts 的导出出口，供离线工具
// 复用同一套判据与阈值。缺样本（nil）原样传入，由判据给出 insufficient_data。
func EvaluateBaselineAlerts(s BaselineSample) []BaselineAlertResult {
	in := baselineInput{
		RunP95Ms:    s.RunP95Ms,
		FailureRate: s.FailureRate,
		HTTP5xxRate: s.HTTP5xxRate,
		PoolBusyPct: s.PoolBusyPct,
	}
	if s.SettleTotal != nil && s.SettleSlow != nil && *s.SettleTotal > 0 {
		in.SettleStats = service.SettleStats{Total: *s.SettleTotal, Slow: *s.SettleSlow}
		in.SettleOK = true
	}
	raw := evaluateBaselineAlerts(in)
	out := make([]BaselineAlertResult, 0, len(raw))
	for _, a := range raw {
		out = append(out, BaselineAlertResult{
			Name:     a.Name,
			State:    BaselineState(a.State),
			Observed: a.Observed,
			Budget:   a.Budget,
		})
	}
	return out
}
