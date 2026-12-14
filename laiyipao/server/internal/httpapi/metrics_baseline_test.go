// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"strings"
	"testing"

	"github.com/laiyipao/server/internal/service"
)

// C11：可观测性基线的判据。全部纯函数/静态检查，不需要 PostgreSQL。
// 纪律（"不伪造监控数据"）：没有观测样本时告警状态必须是 insufficient_data，
// 而不是"健康（ok）"——后者会把"根本没采集到"误报成"系统没问题"。

func TestBaselineThresholdsAreDocumentedNotZero(t *testing.T) {
	// 阈值必须为正、有依据。0 会让"任何值都不告警"变成静默失效。
	if BaselineP95BudgetMs <= 0 {
		t.Errorf("BaselineP95BudgetMs 必须为正（p95 预算），实际 %d", BaselineP95BudgetMs)
	}
	if BaselineFailureRateBudget <= 0 || BaselineFailureRateBudget >= 1 {
		t.Errorf("BaselineFailureRateBudget 必须在 (0,1)，实际 %v", BaselineFailureRateBudget)
	}
	if BaselineSlowSQLMs <= 0 {
		t.Errorf("BaselineSlowSQLMs 必须为正（慢 SQL 阈值），实际 %d", BaselineSlowSQLMs)
	}
	if Baseline5xxRateBudget <= 0 || Baseline5xxRateBudget >= 1 {
		t.Errorf("Baseline5xxRateBudget 必须在 (0,1)，实际 %v", Baseline5xxRateBudget)
	}
}

func TestEvaluateBaselineAlertsNoSamplesIsInsufficientData(t *testing.T) {
	// 关键反假造断言：零样本不得报 ok（那等于凭空宣布"健康"）。
	alerts := evaluateBaselineAlerts(baselineInput{})
	if len(alerts) == 0 {
		t.Fatal("零样本必须产出告警/状态行，不能静默为空")
	}
	for _, a := range alerts {
		if a.State != alertInsufficientData {
			t.Errorf("零样本的 %s 状态应为 %s，实际 %s", a.Name, alertInsufficientData, a.State)
		}
	}
}

func TestEvaluateBaselineAlertsBreaches(t *testing.T) {
	input := baselineInput{
		RunP95Ms:    ptrInt64(800), // > 预算
		FailureRate: ptrFloat64(0.35),
		PoolBusyPct: ptrFloat64(0.95),
		SettleStats: service.SettleStats{Total: 100, Slow: 20, TotalMs: 50000},
		SettleOK:    true,
	}
	alerts := evaluateBaselineAlerts(input)
	byName := map[string]alertState{}
	for _, a := range alerts {
		byName[a.Name] = a.State
	}
	for _, name := range []string{"run_p95", "failure_rate", "db_pool_busy", "settle_slow"} {
		if byName[name] != alertBreach {
			t.Errorf("%s 超阈值应报 %s，实际 %s", name, alertBreach, byName[name])
		}
	}
}

func TestEvaluateBaseline5xxRate(t *testing.T) {
	// 5xx 比率独立的三项状态：缺样本、超预算、在预算内。
	byName := func(alerts []baselineAlert) map[string]alertState {
		m := map[string]alertState{}
		for _, a := range alerts {
			m[a.Name] = a.State
		}
		return m
	}
	if got := byName(evaluateBaselineAlerts(baselineInput{}))["http_5xx_rate"]; got != alertInsufficientData {
		t.Errorf("缺 5xx 样本应为 %s，实际 %s", alertInsufficientData, got)
	}
	if got := byName(evaluateBaselineAlerts(baselineInput{
		HTTP5xxRate: ptrFloat64(0.12),
	}))["http_5xx_rate"]; got != alertBreach {
		t.Errorf("5xx=12%% 超预算应为 %s，实际 %s", alertBreach, got)
	}
	if got := byName(evaluateBaselineAlerts(baselineInput{
		HTTP5xxRate: ptrFloat64(0.01),
	}))["http_5xx_rate"]; got != alertOK {
		t.Errorf("5xx=1%% 在预算内应为 %s，实际 %s", alertOK, got)
	}
}

func TestEvaluateBaselineAlertsHealthyAndPartialInput(t *testing.T) {
	// 全部在预算内 → ok；未提供 db 样本 → 该项 insufficient_data，不得误报 ok。
	alerts := evaluateBaselineAlerts(baselineInput{
		RunP95Ms:    ptrInt64(50),
		FailureRate: ptrFloat64(0.01),
		SettleStats: service.SettleStats{Total: 100, Slow: 0, TotalMs: 5000},
		SettleOK:    true,
	})
	byName := map[string]alertState{}
	for _, a := range alerts {
		byName[a.Name] = a.State
	}
	if byName["run_p95"] != alertOK {
		t.Errorf("p95 在预算内应为 ok，实际 %s", byName["run_p95"])
	}
	if byName["failure_rate"] != alertOK {
		t.Errorf("失败率在预算内应为 ok，实际 %s", byName["failure_rate"])
	}
	if byName["db_pool_busy"] != alertInsufficientData {
		t.Errorf("未提供池样本应为 insufficient_data（不是伪造的 ok），实际 %s", byName["db_pool_busy"])
	}
}

func TestSlowSQLLimitAuditUsesRealSourceNotHardcoded(t *testing.T) {
	// 审计器必须扫描真实源码文本，而不是把"617 条"硬编码成常量输出。
	report := auditSlowSQLLimit("testdata/slowsql",
		"SELECT * FROM legit_bounded WHERE id=$1 LIMIT 10",
		"SELECT * FROM legit_unbounded WHERE id=$1")
	if report.ScannedQueries != 2 {
		t.Errorf("应扫描 2 条查询，实际 %d", report.ScannedQueries)
	}
	if len(report.Unbounded) != 1 || !strings.Contains(report.Unbounded[0], "legit_unbounded") {
		t.Errorf("应点名无 LIMIT 的查询，实际 %+v", report.Unbounded)
	}
	if len(report.Bounded) != 1 || !strings.Contains(report.Bounded[0], "legit_bounded") {
		t.Errorf("应记录有 LIMIT 的查询，实际 %+v", report.Bounded)
	}
	if report.AlertThresholdMs != BaselineSlowSQLMs {
		t.Errorf("报告阈值应引用统一常量，实际 %d vs %d", report.AlertThresholdMs, BaselineSlowSQLMs)
	}
}

func TestSlowSQLTopNPrioritizesUnbounded(t *testing.T) {
	// Top N 排序纪律：无 LIMIT 的优先 → 次数降序 → 文本字典序；n 截断。
	report := slowSQLReport{
		Unbounded: []string{"SELECT * FROM zeta", "SELECT * FROM alpha"},
		Bounded:   []string{"SELECT 1 FROM t LIMIT 1"},
	}
	top := slowSQLTopN(report, 2)
	if len(top) != 2 {
		t.Fatalf("Top 2 应返回 2 条，实际 %d", len(top))
	}
	if top[0].HasLimit || top[1].HasLimit {
		t.Errorf("无 LIMIT 的用例应排在有 LIMIT 之前，实际 %+v", top)
	}
	if top[0].Query != "SELECT * FROM alpha" {
		t.Errorf("同为无 LIMIT 时应按文本字典序稳定排序，实际首条 %q", top[0].Query)
	}
	if slowSQLTopN(report, 0) != nil {
		t.Error("n<=0 应返回 nil，避免无界清单")
	}
}

func ptrInt64(v int64) *int64       { return &v }
func ptrFloat64(v float64) *float64 { return &v }
