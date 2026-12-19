# parity 簇陈旧 review 重审：t274 / t283 / t295 对当前字节（t457）

- 日期：2026-12-19
- 文件：`oa4rust/backend/crates/parity/src/behavior_specs.rs`、`generated_tests.rs`、`lib.rs`（+ 生成器 `scripts/generate_parity_tests.py`）
- 结论：**无真缺陷，零改动**。t274 的唯一 low finding 已修复；t283/t295 本身无 findings，按当前字节重绑。

## 1. 当前字节绑定（sha256）

| 文件 | 当前 sha256 | 与旧结论对比 |
|---|---|---|
| behavior_specs.rs | `2d6e63957c20daa19f7a08265de1a25c139f39313b6352b006ad5af175826d33` | 与 t283/t295 相同 |
| lib.rs | `13225ec641c24cf87cee0c51f53170aa89e85619f1abce824864316738760b86` | 与 t283/t295 相同 |
| generated_tests.rs | `c20caa2e08052b537e447d8a7e8bfab23ba7733cb7182da4813904eded796179` | **与 t283 的 C31CC500 不同** |
| generate_parity_tests.py | `ed27c7fb354ad4fb70f564d4ffdf9462ce75ddcbe81aca08809e7078385b3483` | 与 t295 相同 |

`generated_tests.rs` 的差异经核是**合法的重新生成**：重跑 `scripts/generate_parity_tests.py` 后三个文件 sha256 完全不变（生成器幂等，且当前提交的 generated 就是生成器的输出）。故不是漂移，也不是手改。

## 2. 逐条旧 finding 的当前判定

| 旧结论 | 原文要点 | 当前判定 | 证据 |
|---|---|---|---|
| t274 F1（low） | calendar_manager_list_with_person 与 permission_management_refresh_all_1 是 403 契约，但当时用 route_exists（只挡 404） | **已修复** | `behavior_specs.rs` 里两条 spec 的 `behavior` 均为 `forbidden_without_permission`（按路由字符串定位：`/calendar_assemble_control/calendar/manager/list/with/person/test-id`、`/permission/management/refresh/all`） |
| t274（计数） | 当时自数 (175,21,1,3)=200 | **不再适用（已被 t283 取代）** | 当前 `behavior_specs.rs` 断言与独立统计均为 (170,19,1,3,7)=200 |
| t274（全量） | 当时 2872 passed | **不再适用** | 当前 2877 passed（容器 + 一次性 PG） |
| t283 findings=[] | verdict=pass | **仍成立**（按当前字节重绑） | 见第 3 节：测试全绿、严格性/计数/envelope 均未退化 |
| t295 findings=[] | verdict=pass（我上一轮的复核） | **仍成立** | 同上；lib.rs/behavior_specs 字节未变 |

## 3. 当前字节的独立复核

- **严格 403**：`lib.rs::assert_forbidden_without_permission` 仍是 `assert_eq!(status, axum::http::StatusCode::FORBIDDEN, …)`，只收 403；两条 `#[should_panic]` 变异（200、500）仍在。
- **分类计数**：`generated_tests.rs` 的 behavior 字段实测 `list=170, forbidden=7, object=3, login=1`（共 181 条带 behavior；其余 19 条 route_exists 生成为普通路由测试），与 `behavior_specs.rs` 的 `(170,19,1,3,7)` 断言一致，和 200 条 spec 对齐。
- **真库全量**（Windows 无法链接 parity 测试，故在 `rust:1.100-bookworm` 容器 + 一次性 PG16 上跑）：
  ```
  cargo test --release -p parity --lib
  test result: ok. 2877 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
  ```
  PARITY_EXIT=0。
  （注入反证沿用 t283/t295：它们注入的 behavior_specs 与 lib.rs 字节**至今未变**，变异用例与严格断言仍在；generated_tests 的差异已由生成器幂等证明。）

## 4. 门禁退出码

| 命令 | 退出码 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check -p parity --all-targets` | 0 |
| `cargo +1.100.1 clippy -p parity --all-targets -- -D warnings` | 0 |
| 容器内 `cargo test --release -p parity --lib`（一次性 PG） | 0（2877 passed） |

未碰 `.local.keys`，未 git add/commit/push；一次性 PG 容器已删除。
