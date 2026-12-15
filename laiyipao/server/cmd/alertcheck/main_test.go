// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package main

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// writeTempSample 把内联 JSON 落到临时文件：run 只从文件读，测试也不伪造路径。
func writeTempSample(t *testing.T, body string) string {
	t.Helper()
	p := filepath.Join(t.TempDir(), "sample.json")
	if err := os.WriteFile(p, []byte(body), 0o600); err != nil {
		t.Fatalf("写临时样本: %v", err)
	}
	return p
}

// TestRunTableDriven 覆盖三种输出状态（ok / breach / insufficient_data）
// 与输入错误；退出码和输出关键字都断言，防止状态只打印不影响退出码。
func TestRunTableDriven(t *testing.T) {
	cases := []struct {
		name     string
		body     string
		wantCode int
		wantOut  []string
		wantErr  string
	}{
		{
			name:     "全部有样本且在预算内",
			body:     `{"run_p95_ms":120,"failure_rate":0.01,"http_5xx_rate":0.001,"db_pool_busy":0.4,"settle":{"total":100,"slow":2}}`,
			wantCode: exitOK,
			wantOut:  []string{"run_p95", "ok", "summary: ok=5 breach=0 insufficient_data=0"},
		},
		{
			name:     "p95 超预算",
			body:     `{"run_p95_ms":900}`,
			wantCode: exitBreach,
			wantOut:  []string{"run_p95", "breach"},
		},
		{
			name:     "空对象全是缺样本",
			body:     `{}`,
			wantCode: exitInsufficientData,
			wantOut:  []string{"insufficient_data", "summary: ok=0 breach=0 insufficient_data=5"},
		},
		{
			name:     "breach 优先于 insufficient",
			body:     `{"failure_rate":0.5}`,
			wantCode: exitBreach,
			wantOut:  []string{"failure_rate", "breach", "insufficient_data"},
		},
		{
			name:     "缺少 settle 是缺样本而不是 0 慢结算",
			body:     `{"run_p95_ms":10}`,
			wantCode: exitInsufficientData,
			wantOut:  []string{"settle_slow", "insufficient_data"},
		},
		{
			name:     "settle 零样本仍是 insufficient_data",
			body:     `{"settle":{"total":0,"slow":0}}`,
			wantCode: exitInsufficientData,
			wantOut:  []string{"settle_slow", "insufficient_data"},
		},
		{
			name:     "费率越界",
			body:     `{"failure_rate":1.5}`,
			wantCode: exitInputError,
			wantErr:  "failure_rate",
		},
		{
			name:     "半份 settle 样本",
			body:     `{"settle":{"total":10}}`,
			wantCode: exitInputError,
			wantErr:  "settle",
		},
		{
			name:     "slow 大于 total",
			body:     `{"settle":{"total":1,"slow":2}}`,
			wantCode: exitInputError,
			wantErr:  "settle.slow",
		},
		{
			name:     "未知字段（拼错键名）",
			body:     `{"run_p95":100}`,
			wantCode: exitInputError,
			wantErr:  "unknown field",
		},
		{
			name:     "非法 JSON",
			body:     `{`,
			wantCode: exitInputError,
		},
		{
			name:     "多个 JSON 值",
			body:     `{} {}`,
			wantCode: exitInputError,
		},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			path := writeTempSample(t, tc.body)
			var out, errBuf bytes.Buffer
			got := run([]string{"-in", path}, &out, &errBuf)
			if got != tc.wantCode {
				t.Fatalf("退出码 = %d，期望 %d（stdout=%q stderr=%q）",
					got, tc.wantCode, out.String(), errBuf.String())
			}
			for _, want := range tc.wantOut {
				if !strings.Contains(out.String(), want) {
					t.Errorf("stdout 缺少 %q：\n%s", want, out.String())
				}
			}
			if tc.wantErr != "" && !strings.Contains(errBuf.String(), tc.wantErr) {
				t.Errorf("stderr 缺少 %q：\n%s", tc.wantErr, errBuf.String())
			}
		})
	}
}

func TestRunMissingInFlag(t *testing.T) {
	var out, errBuf bytes.Buffer
	if got := run(nil, &out, &errBuf); got != exitInputError {
		t.Fatalf("缺 -in 时应为 %d，实际 %d", exitInputError, got)
	}
	if !strings.Contains(errBuf.String(), "-in") {
		t.Errorf("错误信息应点名 -in：%s", errBuf.String())
	}
}

func TestRunUnreadableInput(t *testing.T) {
	var out, errBuf bytes.Buffer
	missing := filepath.Join(t.TempDir(), "nope.json")
	if got := run([]string{"-in", missing}, &out, &errBuf); got != exitInputError {
		t.Fatalf("文件不存在时应为 %d，实际 %d", exitInputError, got)
	}
}

// TestSampleFixtureIsHealthy 锁定 testdata 样例是"有样本且全在预算内"的健康
// 快照：文档里的 go run 示例必须可复现 exit 0，否则示例本身会误导。
func TestSampleFixtureIsHealthy(t *testing.T) {
	var out, errBuf bytes.Buffer
	got := run([]string{"-in", filepath.Join("testdata", "alertcheck_sample.json")}, &out, &errBuf)
	if got != exitOK {
		t.Fatalf("样例应 exit %d，实际 %d（stdout=%q stderr=%q）",
			exitOK, got, out.String(), errBuf.String())
	}
	if !strings.Contains(out.String(), "insufficient_data=0") {
		t.Errorf("样例不应有缺样本维度：\n%s", out.String())
	}
}
