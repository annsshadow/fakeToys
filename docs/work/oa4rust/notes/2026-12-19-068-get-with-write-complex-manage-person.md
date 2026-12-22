# GET 带写异味处置：application/list/complex/manage/{person}（t595）

- 日期：2026-12-20
- 来源：`docs/work/oa4rust/notes/2026-12-19-067-auth-matrix-unresolved-and-public-reads.md`（t593 的 M 级记录）
- 范围：`processplatform_assemble_surface/src/application.rs`（注释）、`security_gate_tests.rs`（新增带库用例）

## 1. 取证

`application_list_complex_manage_person`（application.rs:47-84）：

- 写的是什么：`UPDATE PP_E_APPLICATION SET "xupdateTime" = NOW() WHERE xid = $1`（:59），随后回读 `xid/xcreateTime/xupdateTime` 返回 `IdTimeRow`。**只是 touch 最后更新时间，没有业务计数/状态**。
- 门：`require_admin_opt(...)`（:55）在 UPDATE 之前；路径在 `AUTH_EXEMPT_PREFIXES` 内（中间件两门都够不着），所以这道 handler 门是唯一收口。
- 谁依赖它：
  - 前端调用点：`complex/manage` 在 frontend（apps + packages，排除 node_modules/dist）**零命中**。
  - 后端引用：`routes.rs:404`（`.../manage/person` 字面量闭包形态）与 `routes.rs:747`（`.../manage/{person}`），以及 OpenAPI 文档（`openapi/src/lib.rs:28930`）和本 crate 的安全用例。
  - `xupdateTime` 的其它读点都是 SELECT 投影/回读，列表排序用 `xcreateTime`（application.rs 各处 `ORDER BY "xcreateTime" DESC`），**没有按 xupdateTime 排序或判定的消费方**。

## 2. 三方案对比与选择

| 方案 | 风险 | 契约兼容 | 结论 |
|---|---|---|---|
| a) 去掉 GET 里的写 | 响应里的 `xupdateTime` 从 `NOW()` 变回存量值；「零前端调用」不等于「零外部客户端」，legacy 行为可能被外部系统依赖 | **破坏**既有响应语义 | 不选 |
| b) 改 POST / 新路径 | 要改路由、重生成 OpenAPI 与 MCP 工具目录；前端无调用方可同步，收益仅「方法正确」 | 路径契约变了 | 不选（churn 大、收益小） |
| **c) 保留 + 文档化 + 测试钉住** | 无行为变化；把安全性质写成可回归断言 | **完全兼容** | **选定** |

理由：最小风险 + 契约兼容；异味本质是「GET 有副作用」，但既有语义由 admin 门保护，改掉反而引入未知的兼容风险。

## 3. 实施

- `application.rs`：在 R4-7 注释后追加 t595 决策说明（只 touch xupdateTime、admin 门先于写、为何不改 a/b）。
- 新带库用例 `surface_application_manage_person_write_only_after_admin_gate`：
  - 匿名 → **401**；
  - 非 admin 会话 → **403**，且 `xupdateTime` 仍是 `2020-01-01`（**不写**）；
  - admin 会话 → 200，且 `xupdateTime` 被改写。
  - 造数：`PP_E_APPLICATION` 是 `pp_e_application` 的视图（112 迁移），只有基表有 `id`，所以 seed 基表。

GREEN：`surface_application_manage_person_write_only_after_admin_gate ... ok`
全套带库（`-- --ignored`）：`test result: ok. 12 passed; 0 failed`。

**注入反证**（把 `require_admin_opt` 移到 UPDATE 之后，随后按 SHA256 还原一致）：

```
thread '…surface_application_manage_person_write_only_after_admin_gate' panicked:
assertion `left == right` failed: 403 路径不得改写 xupdateTime
  left: "2026-12-19 18:58:44.751593+00"
 right: "2020-01-01"
```

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0 |
| `cargo +1.100.1 clippy -p processplatform_assemble_surface --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| 容器内 `cargo test -p processplatform_assemble_surface --lib -- --ignored`（一次性 PG16） | 0（12 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

前端未改动，故未跑前端门禁。未碰 `.local.keys`，未 git add/commit/push；一次性 PG 已删除。
