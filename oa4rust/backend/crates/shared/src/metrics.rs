// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 进程内指标：HTTP 请求计数 + 延迟直方图，按 Prometheus 文本格式输出。
//!
//! 为什么自己实现而不引 prometheus crate：
//! - 只需要一个计数器和一个直方图，依赖会带来整条采集/编码栈；
//! - 指标名与标签是本服务自己的契约，手写渲染完全可控；
//! - 依赖清单由 dep-security 统一管理，本任务不新增依赖。
//!
//! 基数控制：route 标签取 axum 的 MatchedPath（路由模板，不是原始 URI），
//! 因此 /person/{id} 的百万个 id 只算一条序列；即便如此仍设上限
//! MAX_ROUTE_SERIES，超出的路由折叠为 "__other__"，防止未来新增
//! 动态路由把内存拖成无界增长。method 与 status 天然有界。
//!
//! 并发：全局一把短临界区 Mutex。每次请求只做两次 map 更新，
//! 与 handler 的数据库/密码学开销相比可忽略。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use axum::http::header;
use axum::response::{IntoResponse, Response};

/// 延迟直方图桶上界（秒）。覆盖本地毫秒级接口到慢查询/大导出。
pub const LATENCY_BUCKET_SECONDS: [f64; 12] = [
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

/// route 标签的序列上限：超出后折叠为 OVERFLOW_ROUTE。
pub const MAX_ROUTE_SERIES: usize = 1024;

/// 超出序列上限后的折叠标签。
pub const OVERFLOW_ROUTE: &str = "__other__";

const REQUESTS_TOTAL: &str = "oa4rust_http_requests_total";
const REQUEST_DURATION: &str = "oa4rust_http_request_duration_seconds";

#[derive(Clone)]
struct LatencySeries {
    /// 累积计数：buckets[i] = latency <= LATENCY_BUCKET_SECONDS[i] 的请求数。
    buckets: [u64; LATENCY_BUCKET_SECONDS.len()],
    sum_seconds: f64,
    count: u64,
}

impl Default for LatencySeries {
    fn default() -> Self {
        Self {
            buckets: [0; LATENCY_BUCKET_SECONDS.len()],
            sum_seconds: 0.0,
            count: 0,
        }
    }
}

impl LatencySeries {
    fn observe(&mut self, seconds: f64) {
        for (index, upper) in LATENCY_BUCKET_SECONDS.iter().enumerate() {
            if seconds <= *upper {
                self.buckets[index] += 1;
            }
        }
        self.sum_seconds += seconds;
        self.count += 1;
    }
}

#[derive(Default)]
struct Inner {
    /// (method, route, status) -> 请求数
    requests: BTreeMap<(String, String, u16), u64>,
    /// (method, route) -> 延迟分布
    latency: BTreeMap<(String, String), LatencySeries>,
    /// 已登记的 route 标签（基数上限的判据）。
    routes: BTreeSet<String>,
}

/// 指标注册表。生产用 global()，测试可各自构造实例互不干扰。
#[derive(Default)]
pub struct Metrics {
    inner: Mutex<Inner>,
}

impl Metrics {
    pub fn new() -> Self {
        Self::default()
    }

    /// 记录一次请求。route 应为路由模板（MatchedPath），不是原始 URI。
    pub fn record(&self, method: &str, route: &str, status: u16, latency: Duration) {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let route = if inner.routes.contains(route) || inner.routes.len() < MAX_ROUTE_SERIES {
            inner.routes.insert(route.to_owned());
            route.to_owned()
        } else {
            OVERFLOW_ROUTE.to_owned()
        };
        *inner
            .requests
            .entry((method.to_owned(), route.clone(), status))
            .or_insert(0) += 1;
        inner
            .latency
            .entry((method.to_owned(), route))
            .or_default()
            .observe(latency.as_secs_f64());
    }

    /// 按 Prometheus 文本格式（version 0.0.4）渲染当前快照。
    pub fn render(&self) -> String {
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut out = String::new();

        out.push_str(&format!(
            "# HELP {REQUESTS_TOTAL} Total HTTP requests handled by oa4rust.\n# TYPE {REQUESTS_TOTAL} counter\n"
        ));
        for ((method, route, status), count) in &inner.requests {
            out.push_str(&format!(
                "{REQUESTS_TOTAL}{{method=\"{}\",route=\"{}\",status=\"{}\"}} {}\n",
                escape_label(method),
                escape_label(route),
                status,
                count
            ));
        }

        out.push_str(&format!(
            "# HELP {REQUEST_DURATION} HTTP request latency in seconds.\n# TYPE {REQUEST_DURATION} histogram\n"
        ));
        for ((method, route), series) in &inner.latency {
            let method = escape_label(method);
            let route = escape_label(route);
            for (index, upper) in LATENCY_BUCKET_SECONDS.iter().enumerate() {
                out.push_str(&format!(
                    "{REQUEST_DURATION}_bucket{{method=\"{method}\",route=\"{route}\",le=\"{upper}\"}} {}\n",
                    series.buckets[index]
                ));
            }
            out.push_str(&format!(
                "{REQUEST_DURATION}_bucket{{method=\"{method}\",route=\"{route}\",le=\"+Inf\"}} {}\n",
                series.count
            ));
            out.push_str(&format!(
                "{REQUEST_DURATION}_sum{{method=\"{method}\",route=\"{route}\"}} {}\n",
                series.sum_seconds
            ));
            out.push_str(&format!(
                "{REQUEST_DURATION}_count{{method=\"{method}\",route=\"{route}\"}} {}\n",
                series.count
            ));
        }
        out
    }
}

/// 进程级注册表。
pub fn global() -> &'static Metrics {
    static GLOBAL: OnceLock<Metrics> = OnceLock::new();
    GLOBAL.get_or_init(Metrics::new)
}

/// 给 trace 中间件用的便捷入口。
pub fn record_request(method: &str, route: &str, status: u16, latency: Duration) {
    global().record(method, route, status, latency);
}

/// GET /metrics：Prometheus 文本格式。
pub async fn metrics_endpoint() -> Response {
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        global().render(),
    )
        .into_response()
}

/// 转义 Prometheus 标签值：反斜杠、双引号、换行。
fn escape_label(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_counter_and_histogram_in_prometheus_text_format() {
        let metrics = Metrics::new();
        metrics.record("GET", "/health", 200, Duration::from_millis(1));
        metrics.record("GET", "/health", 500, Duration::from_millis(20));
        let text = metrics.render();

        assert!(
            text.contains("# TYPE oa4rust_http_requests_total counter"),
            "{text}"
        );
        assert!(text.contains(
            "oa4rust_http_requests_total{method=\"GET\",route=\"/health\",status=\"200\"} 1"
        ));
        assert!(text.contains(
            "oa4rust_http_requests_total{method=\"GET\",route=\"/health\",status=\"500\"} 1"
        ));
        // 1ms 落进 le=0.001，20ms 落进 le=0.025；桶是累积计数。
        assert!(text.contains(
            "oa4rust_http_request_duration_seconds_bucket{method=\"GET\",route=\"/health\",le=\"0.001\"} 1"
        ));
        assert!(text.contains(
            "oa4rust_http_request_duration_seconds_bucket{method=\"GET\",route=\"/health\",le=\"0.01\"} 1"
        ));
        assert!(text.contains(
            "oa4rust_http_request_duration_seconds_bucket{method=\"GET\",route=\"/health\",le=\"0.025\"} 2"
        ));
        assert!(text.contains(
            "oa4rust_http_request_duration_seconds_bucket{method=\"GET\",route=\"/health\",le=\"+Inf\"} 2"
        ));
        assert!(text.contains(
            "oa4rust_http_request_duration_seconds_count{method=\"GET\",route=\"/health\"} 2"
        ));
        assert!(text.contains(
            "oa4rust_http_request_duration_seconds_sum{method=\"GET\",route=\"/health\"}"
        ));
    }

    #[test]
    fn route_series_cap_folds_excess_routes_into_overflow_label() {
        let metrics = Metrics::new();
        for index in 0..(MAX_ROUTE_SERIES + 2) {
            metrics.record("GET", &format!("/r{index}"), 200, Duration::from_millis(1));
        }
        let text = metrics.render();
        assert!(
            text.contains(&format!("route=\"{OVERFLOW_ROUTE}\"")),
            "overflow 序列缺失"
        );
        assert!(text.contains(&format!("route=\"/r{}\"", MAX_ROUTE_SERIES - 1)));
        assert!(!text.contains(&format!("route=\"/r{}\"", MAX_ROUTE_SERIES + 1)));
    }

    #[test]
    fn concurrent_records_do_not_lose_updates() {
        let metrics = std::sync::Arc::new(Metrics::new());
        let mut handles = Vec::new();
        for _ in 0..8 {
            let metrics = metrics.clone();
            handles.push(std::thread::spawn(move || {
                for _ in 0..50 {
                    metrics.record("POST", "/login", 200, Duration::from_micros(500));
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let text = metrics.render();
        assert!(text.contains(
            "oa4rust_http_requests_total{method=\"POST\",route=\"/login\",status=\"200\"} 400"
        ));
        assert!(text.contains(
            "oa4rust_http_request_duration_seconds_count{method=\"POST\",route=\"/login\"} 400"
        ));
    }

    #[test]
    fn label_values_escape_quotes_backslashes_and_newlines() {
        assert_eq!(escape_label("a\"b\\c\nd"), r#"a\"b\\c\nd"#);
    }

    #[tokio::test]
    async fn metrics_endpoint_returns_prometheus_content_type() {
        let response = metrics_endpoint().await;
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("text/plain; version=0.0.4; charset=utf-8")
        );
    }
}
