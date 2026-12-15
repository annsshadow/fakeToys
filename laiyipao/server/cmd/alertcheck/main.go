// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// Command alertcheck 是 C18 告警判据的离线出口：读一份观测样本 JSON，
// 复用 internal/httpapi 的基线判据（同一套阈值与状态机），逐项打印
// ok / breach / insufficient_data，并按最重状态给出退出码。
//
// 它只做评估：不采集、不投递、不连任何服务、不接业务请求路径。样本必须由
// 调用方从真实来源（run record 统计 / 连接池统计 / service.SettleStats）导出；
// JSON 里没有的维度一律按缺样本处理，输出 insufficient_data，绝不补零。
//
// 用法：
//
//	go run ./cmd/alertcheck -in cmd/alertcheck/testdata/alertcheck_sample.json
//
// 输入契约（全部字段可选；未知字段直接报错，防止拼错键名被静默当成缺样本）：
//
//	{
//	  "run_p95_ms":    180,    // run record 端到端 p95（毫秒，>= 0）
//	  "failure_rate":  0.012,  // 失败率（0-1 比例）
//	  "http_5xx_rate": 0.002,  // HTTP 5xx 比率（0-1 比例）
//	  "db_pool_busy":  0.42,   // 连接池占用比例（0-1；0.90 即 90%，不是百分数）
//	  "settle": { "total": 320, "slow": 4 } // 结算统计；total 与 slow 必须同时给
//	}
//
// 退出码（契约，供 CI / 告警系统消费）：
//
//	0 = ok：所有维度都有样本且在预算内
//	1 = breach：至少一项超预算（优先于 insufficient_data）
//	2 = insufficient_data：无 breach，但至少一项缺样本
//	3 = 输入/用法错误：参数缺失、文件不可读、JSON 非法、字段越界或半份样本
package main

import (
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"strings"

	"github.com/laiyipao/server/internal/httpapi"
)

// 退出码常量：数值本身就是对外契约，见包注释。
const (
	exitOK               = 0
	exitBreach           = 1
	exitInsufficientData = 2
	exitInputError       = 3
)

// alertFile 是输入 JSON 的线格式。指针 = 可缺省；nil 即"没有样本"。
type alertFile struct {
	RunP95Ms    *int64        `json:"run_p95_ms"`
	FailureRate *float64      `json:"failure_rate"`
	HTTP5xxRate *float64      `json:"http_5xx_rate"`
	DBPoolBusy  *float64      `json:"db_pool_busy"`
	Settle      *settleSample `json:"settle"`
}

// settleSample 是结算统计样本（来自 service.SettleStats 的真实计数）。
type settleSample struct {
	Total *int64 `json:"total"`
	Slow  *int64 `json:"slow"`
}

// validate 拒绝无法解释的样本。宁可直接报错，也不把越界值喂给判据后
// 得出一个看似有意义的结论。
func (f alertFile) validate() error {
	if f.RunP95Ms != nil && *f.RunP95Ms < 0 {
		return fmt.Errorf("run_p95_ms 不能为负: %d", *f.RunP95Ms)
	}
	for _, r := range []struct {
		name string
		v    *float64
	}{
		{"failure_rate", f.FailureRate},
		{"http_5xx_rate", f.HTTP5xxRate},
		{"db_pool_busy", f.DBPoolBusy},
	} {
		if r.v != nil && (*r.v < 0 || *r.v > 1) {
			return fmt.Errorf("%s 必须是 0-1 比例，实际 %v", r.name, *r.v)
		}
	}
	if f.Settle != nil {
		if f.Settle.Total == nil || f.Settle.Slow == nil {
			return errors.New("settle 必须同时给 total 与 slow（半份样本无法判慢结算率）")
		}
		if *f.Settle.Total < 0 || *f.Settle.Slow < 0 {
			return fmt.Errorf("settle 计数不能为负: total=%d slow=%d", *f.Settle.Total, *f.Settle.Slow)
		}
		if *f.Settle.Slow > *f.Settle.Total {
			return fmt.Errorf("settle.slow 不能大于 total: slow=%d total=%d", *f.Settle.Slow, *f.Settle.Total)
		}
	}
	return nil
}

// sample 映射到 httpapi 的导出输入；缺省字段保持 nil（缺样本）。
func (f alertFile) sample() httpapi.BaselineSample {
	s := httpapi.BaselineSample{
		RunP95Ms:    f.RunP95Ms,
		FailureRate: f.FailureRate,
		HTTP5xxRate: f.HTTP5xxRate,
		PoolBusyPct: f.DBPoolBusy,
	}
	if f.Settle != nil {
		s.SettleTotal = f.Settle.Total
		s.SettleSlow = f.Settle.Slow
	}
	return s
}

// run 是可测试的主体：返回退出码而不是直接 os.Exit，便于表驱动单测。
func run(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("alertcheck", flag.ContinueOnError)
	fs.SetOutput(stderr)
	fs.Usage = func() {
		fmt.Fprintln(stderr, "用法: alertcheck -in <样本 JSON>")
		fmt.Fprintln(stderr, "退出码: 0=ok 1=breach 2=insufficient_data 3=输入/用法错误")
	}
	in := fs.String("in", "", "输入样本 JSON 路径（必填）")
	if err := fs.Parse(args); err != nil {
		if errors.Is(err, flag.ErrHelp) {
			return exitOK
		}
		return exitInputError
	}
	if fs.NArg() > 0 {
		fmt.Fprintf(stderr, "[alertcheck] 不接受位置参数: %v\n", fs.Args())
		return exitInputError
	}
	path := strings.TrimSpace(*in)
	if path == "" {
		fmt.Fprintln(stderr, "[alertcheck] 缺少必填参数 -in")
		fs.Usage()
		return exitInputError
	}
	f, err := os.Open(path)
	if err != nil {
		fmt.Fprintf(stderr, "[alertcheck] 打开输入失败: %v\n", err)
		return exitInputError
	}
	defer f.Close()

	var sample alertFile
	dec := json.NewDecoder(f)
	// 未知字段 = 拼错键名的信号；静默忽略会把它伪装成"缺样本"。
	dec.DisallowUnknownFields()
	if err := dec.Decode(&sample); err != nil {
		fmt.Fprintf(stderr, "[alertcheck] 解析 JSON 失败: %v\n", err)
		return exitInputError
	}
	if err := dec.Decode(&struct{}{}); err != io.EOF {
		fmt.Fprintln(stderr, "[alertcheck] 输入必须是单个 JSON 对象（后面还有内容）")
		return exitInputError
	}
	if err := sample.validate(); err != nil {
		fmt.Fprintf(stderr, "[alertcheck] 样本字段非法: %v\n", err)
		return exitInputError
	}

	alerts := httpapi.EvaluateBaselineAlerts(sample.sample())
	breach, insufficient := 0, 0
	for _, a := range alerts {
		observed := a.Observed
		if observed == "" {
			observed = "-" // 无样本时不编造数字
		}
		fmt.Fprintf(stdout, "[alertcheck] %-18s %-18s observed=%-10s budget=%s\n",
			a.Name, a.State, observed, a.Budget)
		switch a.State {
		case httpapi.BaselineBreach:
			breach++
		case httpapi.BaselineInsufficientData:
			insufficient++
		}
	}
	code, verdict := exitOK, "ok"
	if breach > 0 {
		code, verdict = exitBreach, "breach"
	} else if insufficient > 0 {
		code, verdict = exitInsufficientData, "insufficient_data"
	}
	fmt.Fprintf(stdout, "[alertcheck] summary: ok=%d breach=%d insufficient_data=%d => exit %d (%s)\n",
		len(alerts)-breach-insufficient, breach, insufficient, code, verdict)
	return code
}

func main() {
	os.Exit(run(os.Args[1:], os.Stdout, os.Stderr))
}
