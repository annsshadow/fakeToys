// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"fmt"
	"strings"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/service"
)

// renderMetrics 把缓存计数与连接池快照渲染成 Prometheus 文本格式。
//
// 刻意做成**纯函数**：不碰 DB、不碰 fiber.Ctx，于是无 PG 环境也能单测
// 「输出形状是否合法、数值是否对」。若把它塞进 handler 里，就只能起服务
// 才能验，而本机常常连不上库。
//
// 手写而不引 client_golang：只需要几个指标，引一整个注册表/采集器
// 是把「看板缓存命中率」这件事的成本放大了一个数量级。
//
// R50 增加连接池 gauge：池耗尽不会报错，只会让所有接口变慢，
// `acquired / max` 是唯一能提前看出来的信号。
func renderMetrics(st service.CacheStats, ps service.PoolStats, ss service.SettleStats, ac accessAggSnapshot) string {
	var b strings.Builder
	// declared 记录已经写过元数据的指标名。
	//
	// Prometheus 文本格式规定：一个指标名只能有一行 `# HELP` 与一行 `# TYPE`，
	// 解析器遇到第二行直接报错（second HELP line for metric name）。而一次
	// scrape 是**原子**的：一条格式错误会让这次抓取的全部指标一起丢失，
	// 不是只丢某一条。旧实现按样本逐行打印元数据，`access_requests_total`
	// 有 4 身份 × 3 状态段 = 12 份，`access_user_errors` 有 top-N 份。
	declared := map[string]bool{}
	meta := func(name, typ, help string) {
		if declared[name] {
			return
		}
		declared[name] = true
		fmt.Fprintf(&b, "# HELP %s %s\n# TYPE %s %s\n", name, help, name, typ)
	}
	emit := func(name, help string, v int64) {
		meta(name, "counter", help)
		fmt.Fprintf(&b, "%s %d\n", name, v)
	}
	gauge := func(name, help string, v int64) {
		meta(name, "gauge", help)
		fmt.Fprintf(&b, "%s %d\n", name, v)
	}
	emit("laiyipao_dashboard_cache_hits_total", "看板缓存命中总数", st.DashboardHits)
	emit("laiyipao_dashboard_cache_misses_total", "看板缓存未命中总数", st.DashboardMisses)
	emit("laiyipao_leaderboard_cache_hits_total", "榜单缓存命中总数", st.LeaderboardHits)
	emit("laiyipao_leaderboard_cache_misses_total", "榜单缓存未命中总数", st.LeaderboardMisses)

	// R80：结算分段聚合（累计毫秒与该段最慢一次），慢结算总数单独成列。
	emit("laiyipao_settle_total", "成功结算总次数", ss.Total)
	emit("laiyipao_settle_slow_total", "超 SETTLE_SLOW_MS 的结算次数", ss.Slow)
	emit("laiyipao_settle_total_ms_sum", "结算端到端累计毫秒", ss.TotalMs)
	for _, seg := range service.SettleSegmentNames {
		s := ss.Segments[seg]
		emit("laiyipao_settle_seg_"+seg+"_ms_sum", "结算分段累计毫秒", s.SumMs)
		// 单次最慢会回落，是 gauge 不是 counter（counter 的语义是只增，
		// 抓取端会把回落当 reset，rate() 全是噪声）。
		gauge("laiyipao_settle_seg_"+seg+"_ms_max", "结算分段单次最慢毫秒", s.MaxMs)
	}

	// R85：访问身份 × 状态段计数（认证失败率=bad_token 4xx / 请求总数）；
	// 错误 top-N（谁在被打/谁在刷）。进程内口径，多实例用 sum() 聚合。
	// admin#N 是 R86 补的第四态（此前管理端请求全被误标 bad_token）。
	meta("laiyipao_access_requests_total", "counter", "访问请求计数（身份类 × 状态段）")
	for _, identity := range []string{"anon", "bad_token", "user", "admin"} {
		for _, class := range []string{"2xx", "4xx", "5xx"} {
			fmt.Fprintf(&b,
				"laiyipao_access_requests_total{identity=%q,status=%q} %d\n",
				identity, class, ac.Counts[identity][class])
		}
	}
	meta("laiyipao_access_user_errors", "gauge", "单用户 4xx+5xx 计数 top10")
	for _, e := range ac.TopErr {
		fmt.Fprintf(&b, "laiyipao_access_user_errors{user=\"user#%d\"} %d\n", e.UserID, e.Errors)
	}

	gauge("laiyipao_db_pool_total_conns", "连接池当前连接总数", int64(ps.TotalConns))
	gauge("laiyipao_db_pool_idle_conns", "连接池空闲连接数", int64(ps.IdleConns))
	gauge("laiyipao_db_pool_acquired_conns", "连接池被请求占用的连接数", int64(ps.AcquiredConns))
	gauge("laiyipao_db_pool_constructing_conns", "连接池正在建立的连接数", int64(ps.ConstructingConns))
	gauge("laiyipao_db_pool_max_conns", "连接池上限（DB_MAX_CONNS）", int64(ps.MaxConns))
	return b.String()
}

// metrics 暴露进程内缓存计数与连接池快照（Prometheus 文本格式）。
//
// 仅在 `METRICS_ENABLED=true` 时注册（见 Register）。内容是非敏感的
// 计数与池容量，但默认不公开，见 config.MetricsEnabled 的理由。
func (s *Server) metrics(c fiber.Ctx) error {
	c.Set("Content-Type", "text/plain; version=0.0.4; charset=utf-8")
	return c.SendString(renderMetrics(s.Svc.CacheStats(), s.Svc.PoolStats(), s.Svc.SettleStats(), accessMetrics.snapshot()))
}
