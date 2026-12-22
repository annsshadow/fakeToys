# Cargo unused dependency 清理（先证真未用再删）

- 日期：2026-12-19
- 任务：t536
- 范围：`oa4rust/backend` 各 `Cargo.toml`（含根 manifest 的 `[dependencies]`）与 `Cargo.lock`

## 1. 基线：不是 4 条，是 29 条

`cargo +1.100.1 check --workspace` 的 `unused dependency` 提示共 **29 条**（任务描述里只举了
`processplatform_service_processing` 的 md5/bcrypt 与 query_service_processing 的 2 条）：

- `bcrypt` / `md5`：cms_control、component、correlation_service_processing、express、message、
  message_assemble_communicate、process_surface、processplatform_service_processing、
  query_express、query_service_processing（各 2 条）
- `utoipa`：general_assemble_control
- `realtime`：message_assemble_communicate
- `oa4rust_signature`：根 crate
- `uuid`：signature
- `general_assemble_control`、`utoipa-swagger-ui`：openapi
- `orm`：organization_core_entity
- `shared`：parity
- `file_assemble_control`：program_center_core_entity

## 2. 逐条证真未用的方法

对每条，扫描**该 crate 整个目录**的 `.rs` 文件（`src/`、`tests/`、`benches/`、`build.rs`），
按 crate 名精确匹配（`-` 归一为 `_`，如 `utoipa-swagger-ui` → `utoipa_swagger_ui`），
并人工看 `cfg`/feature/宏路径的写法。结果：

- **28 条 0 命中** ⇒ 删除 `[dependencies]` 里的声明（只动该 crate）。
- **`shared`（parity）3051 处命中**（`src/behavior_tests.rs` 等测试代码大量 `shared::testing` /
  `shared::RateLimiter`）⇒ **保留**。cargo 的 lint 只看 lib target，测试里的使用不算。

## 3. 一个「看似未用、实为间接」的真实连锁（utoipa-swagger-ui）

删掉 openapi 的 `utoipa-swagger-ui.workspace = true` 后，工作区条目也变成 unused，我顺手删了它，
结果根 crate 的 **bin** 编译失败：

```
error[E0432]: unresolved import `utoipa_swagger_ui`
  --> src\main.rs:22:5
22 | use utoipa_swagger_ui::{Config, SwaggerUi};
error: could not compile `oa4rust` (bin "oa4rust")
```

原因：真正使用它的是根 crate 的 `src/main.rs:22` 与 `:598`，而 cargo 的 unused 提示是按
**声明它的 crate**（openapi）报的，看不出跨 crate 的真实使用者。

处置：在**根 crate** 的 `[dependencies]` 里直接声明
`utoipa-swagger-ui = { version = "10", features = ["axum", "vendored"] }`（Cargo.toml:26），
openapi 的声明保持删除。之后 `cargo check --workspace --all-targets` 复绿。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0（只剩 parity 的 `shared` 警告，已解释为有意保留） |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 build --workspace`（Windows） | **受既有 printpdf/GNU ld 限制**（`ld.exe: error: export ordinal too large`），与本次依赖清理无关；如实记录 |
| 同上，Linux 容器 `rust:1.100-bookworm` + `cargo build --offline --workspace` | 0 |
| 受影响 crate 定向测试（一次性 PG 55469，已删）：cms_control / component / correlation_service_processing / express / general_assemble_control / message / message_assemble_communicate / oa4rust_signature / openapi / organization_core_entity / process_surface / processplatform_service_processing / program_center_core_entity / query_express / query_service_processing | 0（全部 `test result: ok`，如 processplatform_service_processing 273 passed / 23 ignored） |
| `cargo +1.100.1 fmt --check` | 0 |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0（计数不变：685/539/65/174；282/166/101/497；4/0/0/16） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 限制

- `parity` 的 `shared` 警告**故意保留**：测试代码在用，删了会让 `cargo test -p parity` 编不过。
- 删依赖只影响依赖图，不改任何源码；运行时行为由定向测试覆盖，未做端到端回归。
- `Cargo.lock` 随依赖删除自动更新（同一提交内）。
