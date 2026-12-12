# OA4Rust 核心接口性能基线（第二轮企业级交付）

- 日期：2026-12-09
- 引擎：OA4Rust 后端（debug 构建，cargo test 的 test profile）
- 数据库：本机 PostgreSQL 14（Docker 容器，回环地址 127.0.0.1:5432）
- 采集方式：tests/perf_baseline.rs，每个接口 warm-up 5 次后采集 50 次，单次串行请求
- 运行命令（必须带测试名过滤，否则同一个 test target 里的 integration 场景也会被 --ignored 拉起）：

      DATABASE_URL=postgres://<user>:<password>@localhost:5432/postgres \
        cargo test --test perf_baseline perf_baseline -- --ignored --nocapture

## 结果（毫秒）

| endpoint | n | avg | p50 | p95 | p99 | max |
|---|---|---|---|---|---|---|
| POST /authentication/login | 50 | 9.52 | 9.10 | 10.92 | 18.80 | 18.80 |
| GET  /processplatform/assemble/surface/task/list/my/paging/1/size/20 | 50 | 2.76 | 2.63 | 3.36 | 3.64 | 3.64 |
| GET  /cms/article/list | 50 | 3.80 | 3.72 | 4.41 | 5.33 | 5.33 |
| POST /organization/assemble/control/person/list/filter/1/size/20 | 50 | 4.15 | 4.10 | 4.59 | 4.76 | 4.76 |
| GET  /program/collect/list | 50 | 3.43 | 3.38 | 3.83 | 5.14 | 5.14 |

原始 JSON 行：

    {"avg_ms":9.52,"endpoint":"POST /authentication/login","max_ms":18.8,"p50_ms":9.1,"p95_ms":10.92,"p99_ms":18.8,"sample_count":50}
    {"avg_ms":2.76,"endpoint":"GET  /processplatform/assemble/surface/task/list/my/paging/1/size/20","max_ms":3.64,"p50_ms":2.63,"p95_ms":3.36,"p99_ms":3.64,"sample_count":50}
    {"avg_ms":3.8,"endpoint":"GET  /cms/article/list","max_ms":5.33,"p50_ms":3.72,"p95_ms":4.41,"p99_ms":5.33,"sample_count":50}
    {"avg_ms":4.15,"endpoint":"POST /organization/assemble/control/person/list/filter/1/size/20","max_ms":4.76,"p50_ms":4.1,"p95_ms":4.59,"p99_ms":4.76,"sample_count":50}
    {"avg_ms":3.43,"endpoint":"GET  /program/collect/list","max_ms":5.14,"p50_ms":3.38,"p95_ms":3.83,"p99_ms":5.14,"sample_count":50}

## 解读

- 登录（9.5ms）明显高于列表接口（2.8-4.2ms）：瓶颈是 bcrypt 密码校验的 CPU 成本，
  与 auth login 的实现注释一致；这属于安全成本，不应通过降 cost 来优化。
- 四个列表类接口都在毫秒级，p95 与 p50 的差距小于 1ms，说明连接池与查询都稳定。
- debug 构建的数字偏保守；生产 release 构建应更低。此处只用于「回归对比」，
  不作为容量承诺。

## 指标端点实证

同一次运行在采集结束后以认证身份请求 GET /metrics，返回 Prometheus 文本格式，且
route 标签是路由模板而非原始 URI（基数有界），例如：

    oa4rust_http_requests_total{method="GET",route="/processplatform/assemble/surface/task/list/my/paging/{page}/size/{size}",status="200"} 55
    oa4rust_http_requests_total{method="POST",route="/organization/assemble/control/person/list/filter/{page}/size/{size}",status="200"} 55
    oa4rust_http_request_duration_seconds_bucket{method="GET",route="/cms/article/list",le="0.001"} 0

55 = 5 次 warm-up + 50 次采集。

## 可观测性配套

- GET /metrics：进程内计数器 + 延迟直方图（12 个桶，最长 10s），RBAC 注册为 Authenticated
  （必须带会话令牌；不用 Public，避免匿名泄露内部路由与延迟分布）。
- 访问日志：每个请求一条结构化日志（method / uri / route / status / latency_ms / request_id），
  5xx 为 warn，慢请求为 warn（slow request，含 slow_threshold_ms）。
- 慢请求阈值：环境变量 SLOW_REQUEST_MS，默认 1000ms，0 表示关闭。
