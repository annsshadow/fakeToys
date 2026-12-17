// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// /metrics 的文本格式合法性：每个指标名的 HELP / TYPE 元数据只能出现一次。
//
// # 为什么这是缺陷而不是洁癖
//
// Prometheus 的文本格式明确规定：一个指标名只能有一行 `# HELP` 与一行
// `# TYPE`。抓取端的解析器对第二行直接报错（`second HELP line for metric name`），
// 而**整个抓取是原子的**：一条格式错误会让这次 scrape 的全部指标一起丢失，
// 不是丢掉某一条。也就是「指标看起来有、实际一条都抓不到」。
//
// 旧实现对每个样本都重新打印一遍元数据：`laiyipao_access_requests_total`
// 有 4 身份 × 3 状态段 = 12 份，`laiyipao_access_user_errors` 有 top-N 份。
//
// 另：`_ms_max` 是「单次最慢」，会上下波动，是 gauge 而不是 counter
// （counter 的语义是只增；抓取端会对它的回落当成 reset，rate() 全是噪声）。

import (
	"strings"
	"testing"

	"github.com/laiyipao/server/internal/service"
)

func TestRenderMetricsMetadataIsUnique(t *testing.T) {
	out := renderMetrics(
		service.CacheStats{DashboardHits: 1, LeaderboardMisses: 2},
		service.PoolStats{TotalConns: 2, MaxConns: 10},
		service.SettleStats{
			Total: 3, Slow: 1, TotalMs: 100,
			Segments: map[string]service.SettleSegmentStat{
				"tx_wallet": {Count: 3, SumMs: 20, MaxMs: 9},
				"tx_tasks":  {Count: 3, SumMs: 10, MaxMs: 4},
			},
		},
		accessAggSnapshot{
			Counts: map[string]map[string]int64{
				"anon": {"2xx": 1}, "user": {"5xx": 2},
			},
			TopErr: []accessErrEntry{{UserID: 1, Errors: 3}, {UserID: 2, Errors: 2}, {UserID: 3, Errors: 1}},
		},
	)

	help := map[string]int{}
	typ := map[string]string{}
	for _, line := range strings.Split(out, "\n") {
		f := strings.Fields(line)
		switch {
		case len(f) >= 3 && f[0] == "#" && f[1] == "HELP":
			help[f[2]]++
		case len(f) >= 4 && f[0] == "#" && f[1] == "TYPE":
			if prev, ok := typ[f[2]]; ok && prev != f[3] {
				t.Errorf("指标 %s 的 TYPE 前后不一致：%s vs %s", f[2], prev, f[3])
			}
			typ[f[2]] = f[3]
		}
	}
	for name, n := range help {
		if n != 1 {
			t.Errorf("指标 %s 的 HELP 行了 %d 次（格式只允许 1 次；重复会让抓取端拒收整个响应）", name, n)
		}
	}
	if len(help) == 0 {
		t.Fatalf("输出里没有任何 HELP 行：\n%s", out)
	}
	if got := typ["laiyipao_settle_seg_tx_wallet_ms_max"]; got != "gauge" {
		t.Errorf("单次最慢耗时应是 gauge（会回落），实际 TYPE=%q", got)
	}
	if got := typ["laiyipao_settle_seg_tx_wallet_ms_sum"]; got != "counter" {
		t.Errorf("累计耗时应是 counter，实际 TYPE=%q", got)
	}
}
