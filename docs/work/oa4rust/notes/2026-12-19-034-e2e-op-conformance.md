# e2e-live op 级一致性断言：四族写 operation（t449）

- 日期：2026-12-19
- 目标脚本：`oa4rust/frontend/scripts/openapi_operation_conformance.py`（P1-6 一段只做 GET，本单加二段）
- 端点权威：运行中后端的 `/openapi.json`（仓库无提交的 openapi.json；`--openapi` 默认就是该 URL）。operationId 用规范原文。
- 未改 workflow 契约（`laiyipao-e2e-live.yml` / `oa4rust-web.yml` 的 gated 手动 + 定时不变）；live 模式由新参数启用。

## 1. 四族（按路径模块段匹配，不按口述名字）

`WRITE_FAMILIES = ("read", "task", "taskcompleted", "review")`，且路径含 `/v2/list/create/`。
例：`/processplatform/assemble/surface/read/v2/list/create/{id}/next/{count}`（真实注册路由族）。
若规范里没有这些 POST operation，`--write-families` 会输出 `write_family_operations: 0` 而不是造端点。

## 2. 新增判据（每条都对应一个违规 kind）

对每个写 operation：
1. **匿名 POST 必须 401** → 否则 `anonymous_write_not_rejected`（写端点必须要求会话，200 就是假成功）。
2. **带 `--auth-token` 真调用**：状态码必须在 documented responses 里（否则 `undocumented_status`）；响应若是 JSON，必须通过该 operation 的 schema（`required`/`type`/`properties`/`items` 等，字段存在、类型正确）。
3. **带 `--forbidden-token` 且规范声明 403**：必须 403 → 否则 `forbidden_not_enforced`。

路径参数必须显式给（`--path-param id=... --path-param count=...`），缺值记 `skipped: path_param_missing`，**不造 id**。

## 3. 离线可跑（内置假服务）+ RED → GREEN

`python openapi_operation_conformance.py --self-test` 现在跑两段：原有 GET 段 + 新增写段。
写段的假服务对四族 POST：匿名 401、`Bearer bad` 403、`Bearer good` 200 + 合法 JSON。

GREEN 原文（摘）：

```
  PASS 四族都被枚举出来
  PASS operationId 用规范原文
  PASS 干净实现：四族全部通过（匿名 401 / 授权 200+schema / 无权限 403）
  PASS 注入匿名写成功：四族都必须点名 anonymous_write_not_rejected
  PASS 还原后：四族重新通过
SELFTEST=0
```

RED（注入 `state["anonymous_succeeds"]=True`、且假服务对匿名返回 200 时，断言必须红）：

```
  FAIL 注入匿名写成功：四族都必须点名 anonymous_write_not_rejected
SELFTEST=1
```

（这就是第一次实现的真实 RED：注入臂当时因分支顺序拿不到 200，断言失败；修正假服务分支后转绿。判据本身未放宽。）

## 4. live 模式

```
python openapi_operation_conformance.py \
  --base-url http://127.0.0.1:3005 --openapi http://127.0.0.1:3005/openapi.json \
  --write-families --auth-token <token> --forbidden-token <low-priv-token> \
  --path-param id=<real-id> --path-param count=10 \
  --out-dir /tmp/openapi-conformance
```

输出追加 `write_summary`（枚举数 / 实发数 / 跳过原因 / 通过 / 违规），逐条记录写入
`openapi-conformance/write_ops_report.json`。默认只报告，`--fail-on-new` 且有违规才 exit 1。

**本轮未跑 live**：本机 Windows 无法构建/运行 oa4rust 后端（printpdf 链接上限，既有环境限制），
也没有可连的真实后端；因此真实规范里的四族清单与 401/403 实测留给 e2e-live 轨跑同一脚本。

## 5. 门禁退出码

| 命令 | 结果 |
|---|---|
| `python openapi_operation_conformance.py --self-test` | EXIT=0（10 项 PASS） |
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 见任务回报 |
| `node scripts/check-docs-integrity.mjs` | 见任务回报 |

未碰 `.local.keys`，未 git add/commit/push。
