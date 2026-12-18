# OpenAPI operation 级 conformance（P1-6 最小可跑轨）

- 日期：2026-12-18
- 任务：t330（P1-6）
- 入口：`oa4rust/frontend/scripts/openapi_operation_conformance.py`
- CI：`.github/workflows/oa4rust-web.yml` 的 `e2e-live` job（dispatch 专轨，只报告不阻塞）

## 是什么

对**运行中的后端**逐 operation 发真实请求，用 `/openapi.json` 里声明的响应校验：

- 状态码必须在 documented responses 里（含 `2XX` 范围键与 `default`）；
- 成功响应若声明了 `application/json` content：正文必须是合法 JSON，并通过该
  operation 的 JSON Schema（`$ref` 递归解析）；
- 4xx/5xx 只校验「状态码已声明」——本仓生成的 OpenAPI 不给错误信封写 content，
  对每个 401 都报「有正文」会把报告淹没（首轮实测 40/40 全是这一类）。

最小的 JSON Schema 校验器支持：
`type` / `required` / `properties` / `items` / `enum` / `nullable` / `allOf` / `anyOf` / `oneOf`。
不支持 `format`、`pattern`、数值范围等——本仓文档目前只声明到 `serde_json::Value`，
更多关键字等文档变丰富后再加。

## 覆盖口径

- eligible：`GET` 且路径无 `{param}`、无 required query/header/cookie 参数、未标 `deprecated`；
- 只做 GET：无副作用，可以安全打真库；
- 其余全部跳过并计数（`non_get` / `path_param` / `required_param` / `deprecated`）；
- `--max-ops` 限制本轮请求数（默认 200，0 = 全部）。

## 落地实测（真后端，2026-12-18，本机 Linux 容器 + 临时 PG）

命令：

```bash
python3 frontend/scripts/openapi_operation_conformance.py \
  --base-url http://127.0.0.1:3005 \
  --openapi http://127.0.0.1:3005/openapi.json \
  --out-dir /tmp/openapi-conformance --max-ops 120
```

摘要原文：

```json
{
  "base_url": "http://127.0.0.1:3005",
  "openapi_paths": 2814,
  "eligible_get_operations": 385,
  "attempted": 120,
  "truncated_by_max_ops": 120,
  "skipped_by_reason": {"non_get": 1595, "path_param": 1306},
  "passed": 120,
  "violations_new": 0,
  "violations_baselined": 0
}
```

说明：匿名请求下绝大多数 operation 返回已声明的 401，少数公开读返回 200 且 JSON 合法；
本轮 120 条全部通过。报告落盘为 `openapi-conformance/report.md` 与 `report.json`。

## 注入反证

`--self-test` 起本地 fixture 服务（不依赖真后端），其中 `/conformance/bad` 的响应缺少
schema 的 required 字段、`/conformance/wrong-type` 类型不符、`/conformance/undocumented`
返回未声明状态码。输出原文：

```
  PASS 注入后：schema 缺 required 字段的 operation 必须出现在报告里
  PASS 注入后：类型不符的 operation 必须出现在报告里
  PASS 注入后：未声明状态码的 operation 必须出现在报告里
  PASS 正常 operation 不得误报
  PASS 还原后：/conformance/bad 从报告里消失
```

## 基线机制

`--baseline <json>`：`{"operations": ["GET /some/path", ...]}`。基线内的违规记为
`violations_baselined`，不再算作新违规。默认 exit 0（只报告）；`--fail-on-new` 时
出现未登记违规才 exit 1。CI 目前用默认档（`continue-on-error: true`），失败逐步收进基线。

## CI 接线

`oa4rust-web.yml` 的 `e2e-live`（`if: github.event_name == 'workflow_dispatch'`）：

- `OpenAPI operation conformance（只报告，不阻塞）`：`continue-on-error: true`，
  在 `preflight` 判定后端/前端可达时执行；
- `Upload OpenAPI conformance report`：`if: always()` 上传 artifact `openapi-conformance`
  （`oa4rust/openapi-conformance/`，保留 7 天）。

PR 不受影响：该 job 只在 dispatch 跑，且该步不会让 job 失败。

脚本位置：`oa4rust/frontend/scripts/openapi_operation_conformance.py`（前端 workspace 是 API 契约的
消费方；不在 `oa4rust/backend/scripts/**` 的 gitignore 规则内，干净克隆上必有入口）。

## 已知限制 / 下一步

1. 匿名口径：目前不带登录会话。登录后能覆盖更多 200 响应；需要先接入登录拿到会话。
2. 生成的 OpenAPI 响应 schema 多为 `serde_json::Value`（任意 JSON），所以结构校验目前
   很宽松；文档一旦声明具体 schema，本工具会立即开始校验。
3. 带路径参数的 GET（1306 条）需要合法资源 id，暂不覆盖。
