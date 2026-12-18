# augmentor /metrics Prometheus 文本出口（t357）

- 日期：2026-12-19（工作树取证时间 2026-12-18）
- 来源：docs/work/cross/research/2026-12-18-augmentor-online-benchmark.md 候选 3
- 对齐：laiyipao 的 Prometheus 文本 /metrics 思路（本服务只暴露真实可得的进程内计数）

## 1. 改动

| 文件 | 内容 |
|---|---|
| `augmentor/api/routes/metrics.py`（新增） | `GET /metrics`：7 个无 label 指标族（HELP/TYPE 齐全）、`METRICS_ENABLED` 开关、`MAX_SERIES=64`、`render_metrics()` / `count_series()` |
| `augmentor/api/main.py` | 注册 `metrics.router`（`include_in_schema=False`，运维出口不进 OpenAPI 契约） |
| `augmentor/tests/integration/test_api_metrics.py`（新增） | 19 条：文本/取值/无 label/序列上限/确定性/开关/管道不可用/无缓存/AST 守卫 |

## 2. 指标口径

全部指标**无 label**（序列数 = 指标条数），值为**进程内计数**：多 worker 部署时每个 worker 一份，需要总量时按实例聚合。不加 worker/主机/请求路径 label：它们是部署信息或高基数来源。

| 指标 | 类型 | 来源 |
|---|---|---|
| `augmentor_metrics_pipeline_available` | gauge | 管道与模型后端是否可读（0/1） |
| `augmentor_response_cache_hits_total` | counter | `DiskCache.stats["hits"]` |
| `augmentor_response_cache_misses_total` | counter | `DiskCache.stats["misses"]` |
| `augmentor_response_cache_entries` | gauge | `DiskCache.stats["entries"]` |
| `augmentor_response_cache_bytes` | gauge | `DiskCache.stats["total_size_bytes"]` |
| `augmentor_model_retries_total` | counter | `model_backend.retry_count` |
| `augmentor_model_generate_seconds_total` | counter | `model_backend.total_generate_seconds` |

质量评估次数 / 增强任务数 / checkpoint 数：当前没有进程内计数器（checkpoint 是磁盘文件，读它会变成 IO），**不编造**，故未纳入。

实测文本（真实 DiskCache + 假后端，1 命中 / 1 未命中 / 1 条）：

```
# HELP augmentor_metrics_pipeline_available 1 = 管道与模型后端可用；0 = 不可用（其余指标此时为 0）
# TYPE augmentor_metrics_pipeline_available gauge
augmentor_metrics_pipeline_available 1
# HELP augmentor_response_cache_hits_total 响应缓存命中次数（进程内）
# TYPE augmentor_response_cache_hits_total counter
augmentor_response_cache_hits_total 1
...
augmentor_model_generate_seconds_total 1.25
```

`count_series(text)` = 7 ≤ `MAX_SERIES`(64)。

## 3. 开关选型

`METRICS_ENABLED=false`（0/no/off 同义，大小写无关）→ **404**。理由：明确「未提供」比 200 空体更不容易被误读成「指标全 0」；默认开启。

## 4. 基数守卫（AST）

测试 `TestMetricsCardinalityGuard` 用 `ast` 解析 `metrics.py` 的字符串常量，抽出 `name="..."` 形 label 名，禁止 `user_id / person_id / path / host / request_id / session_id / url / route / ip / email / tenant_id`。

注入反证：把样本行改成 `f'{name}{{user_id="{value}"}} ...'` →

```
E       assert not ({'user_id'} & {'email', 'host', 'ip', 'path', 'person_id', 'request_id', ...})
tests\integration\test_api_metrics.py:144: AssertionError
1 failed, 1 passed
```

还原后 `2 passed`。

## 5. 测试结果

- 定向：`python -m pytest tests/integration/test_api_metrics.py -q -o addopts=""` → **19 passed**。
- 全量：`python -m pytest -q` → **41 failed, 10863 passed, 2 skipped**（10 分钟）。
  - 41 条全部落在「语料普查守卫」族（test_export_census_sentinel_l177 / test_parametrize_ids_l97 / test_parametrize_blind_face_l98 / test_http_exception_passthrough_l265 / test_doc_contract_numbers_l200 / test_missing_file_family_l281 / test_line_ref_content_audit_l342 / test_dot_claim_l342 / test_error_routing_roster_l315 / test_ledger_hash_reachability_l270），是「新增文件/调用后普查常数未重钉」，不是行为缺陷。
  - 原文：`AssertionError: 语料规模现量 (135, 494)，实得 (137, 496)` ⇒ 产品面 +2、测试面 +2，正好对应 4 个未提交新文件：本任务 2 个（metrics.py / test_api_metrics.py）+ 另一成员在途的 2 个（dataset_card.py / test_dataset_card.py）。
  - **未重钉这些共享常数**：它们同时被另一成员的未提交文件影响，现在改会把对方在途工作钉进我的提交，并与其各自的 re-pin 冲突。建议两份工作都落地后统一重钉（可一次性跑一遍拿现量）。
  - 另一条 `test_the_face_is_the_whole_api_tree`：`28 != 27`，是 metrics.py 作为第 28 个 API 文件；同属普查常数。

## 6. 未验证 / 待协调

- 全量 pytest 目前不是绿的（原因见 §5，非本功能缺陷）。
- 未在 CI 上跑；`/api/status` 既有字段语义未改（只新增了独立路由与文件）。
