# 根 crate 三个既有失败守卫：逐个定性与修复

- 日期：2026-12-19（工作树取证时间）
- 任务：t477（来源：t473 报告「根 crate 全量 cargo test 在 HEAD 上有 3 个既有失败」）
- 范围：`oa4rust/backend/tests/{contract_alias_parity,mount_coverage_guard,quoted_relation_guard}.rs`

## 0. 取证环境（先说明限制）

本机是 Windows GNU 工具链，根 crate 链接 printpdf 会失败
（`ld: export ordinal too large`），所以三个守卫都在 Linux 容器里跑：

```
docker run --rm -v D:\WORKSPACE\fakeToys:/work \
  -v C:\Users\user\.cargo\registry:/usr/local/cargo/registry \
  -w /work/oa4rust/backend \
  -e RUSTUP_TOOLCHAIN=1.100.1-x86_64-unknown-linux-gnu \
  -e CARGO_TARGET_DIR=/work/oa4rust/backend/target-linux \
  rust:1.100-bookworm \
  bash -lc 'cargo test --offline -p oa4rust --test contract_alias_parity --test mount_coverage_guard --test quoted_relation_guard'
```

## 1. contract_alias_parity —— 守卫过时（不是产品缺陷）

**不变量**：契约路径别名与旧路径穿过真实中间件栈后，判定应当同权。

**RED 原文**：

```
assertion `left == right` failed:
POST /organization/assemble/personal/person/icon/mockputtopost -> 400 Bad Request，
但旧径 POST /person/icon/mockputtopost -> 401 Unauthorized：中间件判定或路由形态不一致
  left: 400
 right: 401
```

**定性**：这是 R656 的**有意**裁决，不是回归。`shared_http/src/middleware/security.rs:686-711`
的 `alias_middleware_decisions_match_old_paths` 里已经逐维断言：
「头像契约别名（精确路径，所有方法）仍豁免 + Public；旧径 `/person/icon` 家族已收敛为需认证 + Authenticated」
（`icon_auth_pair`）。全栈测试却还要求每一对状态码完全相等，这与那份已文档化的裁决冲突。
实测矩阵：`POST .../person/icon` → 401（handler 自己要求会话），
`POST .../person/icon/mockputtopost` → 400（multipart 提取器先拒），旧径两者都是 401。

**修法（修守卫，不弱化为空断言）**：新增 `DOCUMENTED_DIVERGENCE`（4 条：POST/GET/PUT × 精确路径 +
POST mockputtopost），对登记的 pair 断言

- 旧径必须 401（R656 已收敛为需认证）；
- 别名**不得 2xx**（中间件虽豁免，handler/提取器必须自己拒绝）；
- 条目必须恰好被消费一次；若哪天两侧同权，测试会要求把条目删掉（不许永久豁免）。

其余所有 pair 仍然严格相等，`checked >= 70` 的下限保留。

**GREEN**：`test alias_and_old_path_behave_identically_through_full_stack ... ok`。

## 2. mount_coverage_guard —— 守卫模型不完整（不是产品缺陷）

**不变量**：任何公开 `router()` 的 crate 都必须挂进 `create_app`（防「已注册 ≠ 已挂载」）。

**RED 原文**：

```
以下 crate 公开了 router() 但未 merge 进 create_app（生产 404 风险）：["shared_http"]
```

**定性**：`shared_http::router`（`/health`、`/ready`、`/metrics`）**已经挂载**：
`shared/src/lib.rs:38-40` 把 `shared_http::{... router ...}` 原样 re-export，
`create_app` merge 的是 `shared::router::router(pool)`（`oa4rust/backend/src/lib.rs:84`）。
守卫只按「`.merge(` 后的标识符 = crate 目录名」配对，看不见这层间接挂载。
**不能**直接在 create_app 再 merge 一次：`/health` 等会重复注册，axum 启动即 panic。

**修法（修守卫，保留牙齿）**：新增 `MOUNTED_INDIRECTLY = [("shared_http", "shared")]`，
并且不是写个名字就放行：

- 被指认的 `by` crate **必须**在 merge 集合里；
- 读 `crates/<by>/src/lib.rs`，必须真的含 `shared_http` 与 `router`（re-export 证据）；
- 否则测试失败（例如 shared 不再 re-export 时会红）。

**GREEN**：`test every_crate_with_public_router_is_merged_into_create_app ... ok`。

## 3. quoted_relation_guard —— 守卫误报（不是产品缺陷）

**不变量**：源码里出现的「带引号且含大写」的关系名必须有生效迁移创建，否则 fresh DB 上 SQL 必 500。

**RED 原文**：

```
crates/processplatform_assemble_surface/src/task.rs: 关系 "xupdateTime" 无生效迁移创建
（xupdateTime"。 // 改为读真源 x_task 的真实 COUNT …）
```

**定性**：误报。命中来自 `task.rs:135` 的**注释**：
`// F5/F6：原实现名为 count 却对只读快照表 PP_C_TASK 执行 UPDATE "xupdateTime"。`
扫描器把注释里的 `UPDATE "xupdateTime"` 当成了 SQL 的 `UPDATE <relation>`。

**修法（修守卫，判据不变）**：新增 `strip_rust_comments`（字符串感知：`//` 行注释、`/* */`
块注释；字符串里的 `//`（URL）与注释里的引号都不误剥），主循环改为
`strip_cfg_test_modules(&strip_rust_comments(&text))`。
新增自检 `guard_ignores_sql_keywords_inside_comments`：三种注释形态不报，
正对照「真 SQL 字符串 `UPDATE \"xupdateTime\"` 仍必须抓到」，且 URL 里的 `//` 不被剥掉。

**GREEN**：

```
test guard_ignores_sql_keywords_inside_comments ... ok
test guard_has_teeth_reverse_injection ... ok
test parse_created_name_survives_multibyte_and_still_parses ... ok
test every_quoted_uppercase_relation_is_created_by_a_migration ... ok
test result: ok. 4 passed; 0 failed
```

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets`（Windows host） | 0 |
| `cargo +1.100.1 fmt --check` | 0（先 `cargo fmt -p oa4rust`） |
| 三个守卫（Linux 容器） | 0（1 + 1 + 4 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 结论汇总

| 守卫 | 定性 | 处理 |
|---|---|---|
| contract_alias_parity | 守卫过时（与 R656 已文档化的有意差异冲突） | 修守卫：登记有意差异并保留严格相等作为默认 |
| mount_coverage_guard | 守卫模型不完整（看不见 re-export 间接挂载） | 修守卫：间接挂载表 + re-export 证据核对 |
| quoted_relation_guard | 守卫误报（把注释当 SQL） | 修守卫：剥注释（字符串感知）+ 自检 |

三个都不是产品缺陷，但也都没有被「跳过」：每个都有 RED 原文、修法与 GREEN 证据。
