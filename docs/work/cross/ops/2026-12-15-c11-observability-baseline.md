# C11 可观测性与性能基线实施记录（evolution-round2 / t5）

- 日期：2026-12-15
- 路线图定义：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:61`
- 执行人：observability-eng
- 范围纪律：**最小可本地验证**。不接任何业务写路径、不引入真值（无真实域名/IP/密钥/口令），OTLP 端点只写配置形状与占位符。

## 1. 目标

补齐 C11 定义的五条基线能力：**OTLP 导出端点配置（占位符）+ DB 池 / 5xx / 慢 SQL 告警判据 + p95 预算 + LIMIT 清单与 Top N 修复范式**。

基线（路线图原话）："只 2 个 HTTP 指标、无告警；617 处无 LIMIT 查询；线上 OTel 语义约定成熟"。

## 2. 现有基建盘点（诚实：多为前序提交已有）

| 能力 | 位置 | 状态 |
|---|---|---|
| Prometheus 文本指标 `/metrics` | `laiyipao/server/internal/httpapi/metrics.go` | 已有：`renderMetrics(st, ps, ss, ac)` 纯函数，输出缓存命中/结算聚合/access 状态计数/5 个 DB 池 gauge；开关 `config.MetricsEnabled` |
| 告警判据骨架 | `laiyipao/server/internal/httpapi/metrics_baseline.go`（前序提交 `4bf9b5b88`） | 已有：`evaluateBaselineAlerts` + p95 500ms / 失败率 5% / 池占用 90% / settle_slow 5% 四项；缺样本=`insufficient_data` 纪律 |
| p95 预算守卫 | `laiyipao/server/scripts/check-slo.mjs` + `slo_baseline.json`（C18 teammate 落地中） | 已有：预算线 + >20% 漂移复核线 + 缺样本 MISSING |
| 客户端 run-record p95 | `auto-checkin/src/metrics.ts` + `test/metrics.test.ts` | 已有：`computeRunMetrics` 从 C23 JSONL 算 p95/失败率，188 测试全绿 |
| LIMIT 基线清单 | `oa4rust/backend/docs/audits/artifacts/limit_unbounded.tsv` + `scripts/limit_scan.py` | 已有：CI ratchet（只减不增）+ 端点级计数 |

**真实缺口**（本次补齐）：① OTLP 端点配置（此前 grep 零命中）；② 独立 5xx 比率告警判据；③ 慢 SQL LIMIT **Top N 清单排序**能力。

## 3. 本次改动（laiyipao/server）

### 3.1 OTLP 端点配置占位符
- `internal/config/config.go`：新增 `Config.OTLPEndpoint string`，Load 时读 `OTEL_EXPORTER_OTLP_ENDPOINT`；新增纯函数 `normalizeOTLPEndpoint(v)` 只放行 `http(s)://`（空串=不上报，非法 scheme 一律拒绝）。仓库内**不写真实端点**，值由部署环境注入。
- `internal/config/config_test.go`：`clearEnv` 补入 `METRICS_ENABLED` / `OTEL_EXPORTER_OTLP_ENDPOINT`；新增 `TestNormalizeOTLPEndpoint`（占位符 `<OTLP_HOST>`）、`TestLoadOTLPEndpointDefaultEmpty`、`TestLoadOTLPEndpointFromEnvPlaceholder`。

### 3.2 5xx 告警判据
- `internal/httpapi/metrics_baseline.go`：新增 `Baseline5xxRateBudget=0.05`、`baselineInput.HTTP5xxRate *float64`，`evaluateBaselineAlerts` 产出 `http_5xx_rate` 一项（缺样本=insufficient_data / 超 5%=breach / 内=ok）。与 `failure_rate` 语义分离：后者是 run record 客户端重试口径，`http_5xx_rate` 是服务端响应码口径，探针可直接映射。
- `internal/httpapi/metrics_baseline_test.go`：`TestEvaluateBaseline5xxRate` 覆盖三态；阈值文档测试补 `Baseline5xxRateBudget`。

### 3.3 慢 SQL LIMIT Top N 清单能力
- `internal/httpapi/metrics_baseline.go`：`slowSQLReport` 增 `SlowSQLTopN []slowSQLCase`；新增 `slowSQLCase{Query,HasLimit,Count}` 与 `slowSQLTopN(r,n)`——排序键"无 LIMIT 优先 → 次数降序 → 文本字典序（稳定）"，`n<=0` 返回 nil（避免无界清单）。
- `internal/httpapi/metrics_baseline_test.go`：`TestSlowSQLTopNPrioritizesUnbounded` 验证排序与截断。

## 4. 告警判据总表（本地可验证，阈值均可从常量读出）

| 告警项 | 预算线 | 缺样本状态 | 数据来源（真实来源，不伪造） |
|---|---|---|---|
| `run_p95` | ≤500ms | insufficient_data | C23 run record → auto-checkin `computeRunMetrics` |
| `failure_rate` | ≤5% | insufficient_data | run record 失败/总数 |
| `http_5xx_rate` | ≤5% | insufficient_data | 服务端响应码口径（本次新增判据） |
| `db_pool_busy` | ≤90% | insufficient_data | `service.PoolStats` 池占用 |
| `settle_slow` | ≤5% | insufficient_data | `service.SettleStats.Slow/Total` |
| 慢 SQL 阈值 | 500ms | — | 审计清单 + `limit_scan.py` ratchet |

纪律：所有读数必须由调用方从真实来源传入；缺样本一律 `insufficient_data`，绝不降级为 `ok`。

## 5. LIMIT 清单与 Top N 修复范式

### 5.1 口径澄清（重要，避免夸大）
路线图基线写"617 处无 LIMIT"，但当前 CI ratchet 基线 `limit_unbounded.tsv`（2026-10-28 复核）实为 **74 文件 / 373 端点**（`unbounded` + `parent_key` 两类，均"已人工复核暂未加 LIMIT"，不是"已批准无界"）。617 是历史全量口径，373 是当前复核基线。**不声称已修完任何一批**，本项只交付清单与 Top N 修复范式。

### 5.2 Top N（按端点计数降序，来自 TSV 真实数据）

| # | 文件 | bucket | 端点数 | 样例 SQL |
|---|---|---|---|---|
| 1 | `crates/processplatform_assemble_surface/src/lib.rs` | unbounded | 73 | `SELECT id,name,category,version,creator,create_time,update_time FROM x_process_surface WHERE category=$1 ORDER BY create_time DESC` |
| 2 | `crates/organization_assemble_control/src/lib.rs` | unbounded | 29 | `SELECT id,name,unit_id,type,... FROM x_org_group ORDER BY create_time DESC` |
| 3 | `crates/attendance_assemble_control/src/lib.rs` | unbounded | 23 | `SELECT id,rule_name,rule_type,enabled,description FROM x_attendance_assemble_control_rule ORDER BY create_time` |
| 4 | `crates/processplatform_service_processing/src/lib.rs` | unbounded | 22 | `SELECT id,title,activity,... FROM x_task WHERE work=$1` |
| 5 | `crates/file_assemble_control/src/lib.rs` | unbounded | 22 | `SELECT id,name,enabled FROM x_file_assemble_control_storage_pool ORDER BY id` |

### 5.3 修复范式（本地 fixture 验证，不改生产 .rs）
修复一条 = 在 ORDER BY 后加 `LIMIT <page_size>`（分页参数化），并从 `limit_unbounded.tsv` 删一条 + `limit_scan.py --update` 收紧基线。例：

```
-- 修复前（unbounded）
SELECT id, name, category, version, creator, create_time, update_time
FROM x_process_surface WHERE category = $1 ORDER BY create_time DESC
-- 修复后（bounded，page_size 由调用方约束）
SELECT id, name, category, version, creator, create_time, update_time
FROM x_process_surface WHERE category = $1 ORDER BY create_time DESC LIMIT $2
```

本地验证用 fixture `internal/httpapi/testdata/slowsql/sample.go` 的 bounded/unbounded 两条样例 + `TestSlowSQLLimitAuditUsesRealSourceNotHardcoded`（审计器必须扫真实源码文本，不硬编码 617）。**未改动任何 oa4rust 生产文件**：其工作树正被其他 teammate（toolchain-upgrader / ops-infra）改动，且 TSV 是 CI ratchet，跨组改动会冲突；Top N 实际落地留给负责 oa4rust 的 teammate / 后续单独变更。

## 6. 本地验证结果

### 6.1 通过的测试（本次实跑）
```
cd laiyipao/server
go test ./internal/config/ -count=1                          → ok (0.110s)
go test ./internal/httpapi/ -run 'TestRenderMetrics|TestBaseline|TestEvaluateBaseline|TestSlowSQL' -count=1 → ok (0.059s)
```
- `TestNormalizeOTLPEndpoint` / `TestLoadOTLPEndpoint*` / 阈值 / 5xx 三态 / Top N 排序 / 审计器真实源 / 纯函数 metrics 渲染——全绿。
- `gofmt -w` 已对 4 个改动文件执行。

### 6.2 DB 依赖验证（本地跳过，如实标注）
- `TestPoolStatsAreConsistent`（`internal/httpapi/metrics_test.go:98`）依赖真实 PostgreSQL scratch 库，本地环境 5432 端口无服务，报 `建一次性库失败：failed to connect ... actively refused`。这是环境依赖失败，**非代码缺陷**，按任务要求标注"本地跳过"；该测试不在本次改动范围。
- `limit_scan.py` 的 ratchet 全量校验依赖 oa4rust 工作树一致性，本次未改生产 .rs，未触发；清单 Top N 由静态读取 TSV 得出，已本地核对计数（74 行/373 端点）。

### 6.3 禁止真值入库自检
- 新增代码/测试/文档仅含占位符 `<OTLP_HOST>`、本地回环口径与表名；无密钥、真实域名/IP、个人路径。
- `git status --porcelain` 中本人改动仅 4 个文件（`config.go`、`config_test.go`、`metrics_baseline.go`、`metrics_baseline_test.go`），未触碰 `.local.keys` / `.env` 等真值文件。

## 7. 变更清单（本人 in-scope）

| 文件 | 改动 |
|---|---|
| `laiyipao/server/internal/config/config.go` | +OTLPEndpoint 字段/接线 +normalizeOTLPEndpoint |
| `laiyipao/server/internal/config/config_test.go` | clearEnv 补 2 键 +3 个 OTLP 测试 |
| `laiyipao/server/internal/httpapi/metrics_baseline.go` | +5xx 判据 +慢 SQL Top N 能力 +sort import |
| `laiyipao/server/internal/httpapi/metrics_baseline_test.go` | +5xx 三态测试 +Top N 排序测试 +阈值断言 |
| `docs/work/cross/ops/2026-12-15-c11-observability-baseline.md` | 本文档 |

## 8. 未覆盖 / 交接
- OTLP **实际导出器接入**（OTel SDK exporter）未实现：本仓库 go.mod 无 opentelemetry 依赖，引入属依赖变更，超出"最小可本地验证"范围；本次只落地端点配置形状与告警判据，导出器实现需单独评估。
- 5xx 比率的**实际采集**（从 HTTP 中间件计数 5xx/总数喂入 `baselineInput.HTTP5xxRate`）未接线：`metrics.go` 已有 `access_requests_total{status}`，探针侧可按标签聚合；判据已就位，接线留给可观测性平台侧。
- oa4rust Top N 的**生产修复 + TSV ratchet 收紧**：跨 teammate 工作树，留给 oa4rust 负责人。
