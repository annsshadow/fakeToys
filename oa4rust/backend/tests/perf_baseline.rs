// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! OA4Rust 性能基线测试（第二轮企业级交付）
//!
//! 独立的集成测试目标，镜像 tests/integration_runner.rs：
//! 初始化一次性测试数据库、启动完整应用、然后对核心接口做延迟基线：
//!
//!   (a) POST /authentication/login                                   认证（bcrypt）路径
//!   (b) GET  /processplatform/.../task/list/my/paging/1/size/20       待办列表
//!   (c) GET  /cms/article/list                                        文档列表
//!   (d) POST /organization/assemble/control/person/list/filter/...   通讯录
//!   (e) GET  /program/collect/list                                    收藏列表
//!
//! 每个接口先 warm-up 再采集 ITERATIONS 次，输出 avg / p50 / p95 / p99 / max：
//! 一行 JSON（CI artifact 用）加一行 Markdown 表格（直接贴进
//! docs/performance-baseline.md）。采集完再以认证身份请求一次 /metrics，
//! 验证指标端点在同一进程内真实可读。
//!
//! 运行方式（仅在安静机器上、带 --ignored 跑，避免被其它测试噪声干扰）：
//!   cargo test --test perf_baseline -- --ignored --nocapture
//!
//! 环境变量：
//! - DATABASE_URL - 管理员连接 URL（默认 postgres://oa4rust:password@localhost:5432/postgres）
//!
//! 注意：本文件是一个独立的 [[test]] 目标，未修改 integration_runner.rs
//! 或 integration_tests/scenarios/mod.rs。

mod integration_tests;

use std::time::{Duration, Instant};

use reqwest::{Client, Method};
use serde_json::json;
use tracing::info;

/// 每个接口的采集次数（不含 warm-up）。
const ITERATIONS: usize = 50;
/// warm-up 次数：预热连接池 / 查询计划缓存 / bcrypt 相关分配。
const WARMUP: usize = 5;

/// 一个待压测的调用。
struct Case {
    name: &'static str,
    method: Method,
    path: &'static str,
    body: Option<serde_json::Value>,
    auth: bool,
}

/// 核心接口矩阵。路径与前端门面（packages/apis/src/domainFacades.ts）一致。
fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "POST /authentication/login",
            method: Method::POST,
            path: "/authentication/login",
            body: Some(json!({ "credential": "it-admin", "password": "password123" })),
            auth: false,
        },
        Case {
            name: "GET  /processplatform/assemble/surface/task/list/my/paging/1/size/20",
            method: Method::GET,
            path: "/processplatform/assemble/surface/task/list/my/paging/1/size/20",
            body: None,
            auth: true,
        },
        Case {
            name: "GET  /cms/article/list",
            method: Method::GET,
            path: "/cms/article/list",
            body: None,
            auth: true,
        },
        Case {
            name: "POST /organization/assemble/control/person/list/filter/1/size/20",
            method: Method::POST,
            path: "/organization/assemble/control/person/list/filter/1/size/20",
            body: Some(json!({})),
            auth: true,
        },
        Case {
            name: "GET  /program/collect/list",
            method: Method::GET,
            path: "/program/collect/list",
            body: None,
            auth: true,
        },
    ]
}

/// 性能基线主测试。
///
/// #[ignore] 与 integration_runner 保持一致：无 PostgreSQL 时 cargo test
/// 不会触碰它，只有显式 --ignored 才运行。
#[ignore = "requires a running PostgreSQL server"]
#[test]
fn perf_baseline() {
    // 同步测试函数内自建一个多线程 tokio runtime 来驱动异步的
    // 数据库初始化与 HTTP 服务启动（与 helpers::setup_test_server 一致）。
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime for perf baseline");

    // 1) 同步初始化一次性测试数据库（init_test_database 内部自管 tokio runtime，
    //    必须在同步上下文调用，绝不能包进 runtime.block_on，否则触发
    //    "Cannot start a runtime from within a runtime" panic）。
    let _ctx = integration_tests::db::init_test_database();
    let pool = _ctx.pool();

    // 关闭限流以测量成功路径延迟（仅本测试进程生效，生产不受影响）。
    unsafe {
        std::env::set_var("OA4RUST_AUTH_RATE_LIMIT", "100000");
    }
    unsafe {
        std::env::set_var("OA4RUST_GENERAL_RATE_LIMIT", "100000");
    }

    runtime.block_on(async {
        // 2) 启动完整应用，拿到 addr / 后台句柄 / 已签发的 admin token
        let (addr, handle, token) = integration_tests::helpers::setup_test_server(pool.clone())
            .await
            .expect("failed to start test server for perf baseline");

        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("failed to build reqwest client");

        let base = format!("http://{}", addr);
        let auth_header = format!("Bearer {}", token);

        println!(
            "=== OA4Rust perf baseline (iterations={}, warmup={}) ===",
            ITERATIONS, WARMUP
        );
        println!("| endpoint | n | avg ms | p50 ms | p95 ms | p99 ms | max ms |");
        println!("|---|---|---|---|---|---|---|");

        // 3) 逐接口 warm-up + 采集 + 汇总
        for case in cases() {
            let samples = measure(&client, &base, &auth_header, &case).await;
            let sorted = sorted(&samples);
            println!(
                "| {} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
                case.name,
                sorted.len(),
                avg(&sorted),
                percentile(&sorted, 50.0),
                percentile(&sorted, 95.0),
                percentile(&sorted, 99.0),
                sorted.last().copied().unwrap_or(0.0),
            );
            let stats = json_stats(case.name, &sorted);
            println!("{}", stats);
            info!(target: "perf_baseline", "baseline_result = {}", stats);
        }

        // 4) 指标端点实证：同一进程内的真实请求必须看得到计数与直方图。
        let metrics_resp = client
            .get(format!("{}/metrics", base))
            .header("Authorization", &auth_header)
            .send()
            .await
            .expect("metrics request failed");
        let metrics_status = metrics_resp.status();
        let metrics_body = metrics_resp.text().await.expect("metrics body");
        assert_eq!(
            metrics_status,
            reqwest::StatusCode::OK,
            "GET /metrics returned {metrics_status}"
        );
        assert!(
            metrics_body.contains("oa4rust_http_requests_total"),
            "metrics body missing request counter"
        );
        assert!(
            metrics_body.contains("oa4rust_http_request_duration_seconds"),
            "metrics body missing latency histogram"
        );
        println!("=== /metrics (authenticated) head ===");
        for line in metrics_body.lines().take(10) {
            println!("{}", line);
        }

        // 5) 关闭后台 HTTP 服务
        handle.abort();
    });
}

/// 对单个接口做 warm-up + N 次采集，返回毫秒样本。
async fn measure(client: &Client, base: &str, auth_header: &str, case: &Case) -> Vec<f64> {
    for _ in 0..WARMUP {
        let (status, body) = send_once(client, base, auth_header, case)
            .await
            .expect("warmup request failed");
        assert!(
            status.is_success(),
            "{} warmup returned {}: {}",
            case.name,
            status,
            truncate(&body)
        );
        assert!(
            !body.contains("\"type\":\"error\""),
            "{} warmup returned error envelope: {}",
            case.name,
            truncate(&body)
        );
    }

    let mut samples = Vec::with_capacity(ITERATIONS);
    for iteration in 0..ITERATIONS {
        let start = Instant::now();
        let (status, body) = send_once(client, base, auth_header, case)
            .await
            .expect("perf request failed");
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(
            status.is_success(),
            "{} returned {} at iter {}: {}",
            case.name,
            status,
            iteration,
            truncate(&body)
        );
        // 认证类接口用 HTTP 200 承载业务错误（如密码错），只看状态码会测到失败路径。
        assert!(
            !body.contains("\"type\":\"error\""),
            "{} returned error envelope at iter {}: {}",
            case.name,
            iteration,
            truncate(&body)
        );
        samples.push(elapsed_ms);
    }
    samples
}

/// 发一次请求并读完响应体。
async fn send_once(
    client: &Client,
    base: &str,
    auth_header: &str,
    case: &Case,
) -> reqwest::Result<(reqwest::StatusCode, String)> {
    let mut request = client.request(case.method.clone(), format!("{}{}", base, case.path));
    if case.auth {
        request = request.header("Authorization", auth_header);
    }
    if let Some(body) = &case.body {
        request = request.json(body);
    }
    let response = request.send().await?;
    let status = response.status();
    let text = response.text().await?;
    Ok((status, text))
}

fn truncate(body: &str) -> String {
    body.chars().take(300).collect()
}

fn sorted(samples: &[f64]) -> Vec<f64> {
    let mut values = samples.to_vec();
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    values
}

fn avg(sorted: &[f64]) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted.iter().sum::<f64>() / sorted.len() as f64
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((p / 100.0) * (sorted.len() as f64 - 1.0)).round() as usize;
    sorted[index]
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// 机器可读的 JSON 统计对象，供 CI artifact 或脚本消费。
fn json_stats(name: &str, sorted: &[f64]) -> serde_json::Value {
    json!({
        "endpoint": name,
        "sample_count": sorted.len(),
        "avg_ms": round2(avg(sorted)),
        "p50_ms": round2(percentile(sorted, 50.0)),
        "p95_ms": round2(percentile(sorted, 95.0)),
        "p99_ms": round2(percentile(sorted, 99.0)),
        "max_ms": round2(sorted.last().copied().unwrap_or(0.0)),
    })
}
