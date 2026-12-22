# C3 id+deleted 删除回执收敛（第 3 批：attendance_core_entity / search）（t943）

- 日期：2026-12-21
- 任务：t943（attempt 2，id `e9a4d30c-f260-4cf5-954d-89aee3915ef0`）。C3 收敛续作，本轮完成 2 个 crate：`attendance_core_entity`、`search`（覆盖「attendance/search 优先」项）。
- 纪律：不碰 `.local.keys`，未做 git 操作，未引入真实环境值。他人并发改动只观察不介入。

## 1. 口径（captain 已定，沿用前批）

- 删除回执形状 `{"id": "<id>", "deleted": <bool>}` 用手写 `Map::from_iter([("id", Value::String(id)), ("deleted", Value::Bool(<布尔>))])` 表达的 crate，逐 crate 自建同形强类型 DTO `IdDeletedRow { id: String, deleted: bool }`，**不扩大 shared 公开面**。
- 每 crate 配 4 支契约测试：序列化恰好两键且 deleted 为 bool（`serializes_exactly_two_keys`）、`deleted=false` 仍是 bool（`false_stays_bool`）、每处各用一次 `IdDeletedRow {`（`used_once_per_site`）、逐字形态钉住处理器传入值（`literal_passes_handler_values`）。
- 每个 crate 完成一次注入反证（改成错误字面量 → 仅目标契约精确红 → SHA256 还原字节一致）。
- `id` 是路径参数、无查询行来源，故不提供 `from_row`（与 cms/hotpic 等既有 DTO 一致）。`deleted` 的布尔来源逐处取证，不臆造。

## 2. 取证（改前）

全局 grep `("deleted", Value::Bool` 与 `Map::from_iter([("id"` 交叉比对，片段形态：

| crate | 位置 | 改前形态 | deleted 来源 |
|---|---|---|---|
| `attendance_core_entity` | `lib.rs:309` | `("id", Value::String(id)), ("deleted", Value::Bool(true))` | 常量 `true`（`query_one_raw` 返回 Some 才进成功分支，否则 `ownership_error` 提前返回） |
| `attendance_core_entity` | `lib.rs:449` | `("deleted", Value::Bool(deleted.rows_affected > 0))` | `DeleteResult::rows_affected > 0` |
| `search` | `lib.rs:849-850` | `("deleted", Value::Bool(n > 0))` | 软删 UPDATE 影响行数 `n > 0` |
| `search` | `lib.rs:1009-1010` | `("deleted", Value::Bool(deleted))` | `shared::crud_delete` 的布尔返回值 |

两 crate 的 `Cargo.toml` 均已含 workspace 级 `serde` / `serde_json` 依赖，无需新增依赖。

## 3. 改动

| 文件 | 变更 |
|---|---|
| `oa4rust/backend/crates/attendance_core_entity/src/dto/mod.rs` | 新增 `pub mod id_deleted_row;` |
| `oa4rust/backend/crates/attendance_core_entity/src/dto/id_deleted_row.rs` | 新建 DTO + 4 契约；`literal_passes_handler_values` 断言 `(from_rows, constants)==(1,1)`，认 `id, deleted: deleted.rows_affected > 0` 与 `id, deleted: true` 两种形态 |
| `oa4rust/backend/crates/attendance_core_entity/src/lib.rs` | `use crate::dto::id_deleted_row::IdDeletedRow;`；2 处 `Map::from_iter` 改为 `serde_json::to_value(IdDeletedRow { id, deleted: … }).expect(…)`（`:309` 常量 true / `:449` rows_affected>0） |
| `oa4rust/backend/crates/search/src/dto/mod.rs` | 新建 `pub mod id_deleted_row;` |
| `oa4rust/backend/crates/search/src/dto/id_deleted_row.rs` | 新建 DTO + 4 契约；`literal_passes_handler_values` 断言 `(from_rows, from_crud)==(1,1)`，认 `id, deleted: n > 0` 与 `id, deleted: deleted` |
| `oa4rust/backend/crates/search/src/lib.rs` | 新增 `pub mod dto;` + `use crate::dto::id_deleted_row::IdDeletedRow;`；2 处改为 `IdDeletedRow { id, deleted: n>0 / deleted }` |

DTO 定义两 crate 一致：

```rust
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdDeletedRow {
    pub id: String,
    pub deleted: bool,
}
```

## 4. GREEN（基线）

容器 `oa4rust-t115-rust`（`rust:1.100-bookworm`，挂载 `D:/WORKSPACE/fakeToys`→`/workspace`，`CARGO_NET_OFFLINE=true`，`bash -c` 非 login；`bash -lc` 会重置 PATH 报 cargo not found）：

```
docker exec oa4rust-t115-rust bash -c 'cd /workspace/oa4rust/backend && CARGO_NET_OFFLINE=true /usr/local/cargo/bin/cargo test -p attendance_core_entity -p search --lib id_deleted --no-fail-fast'
```

- `attendance_core_entity`：`4 passed; 0 failed`（`dto::id_deleted_row::dto_contract_tests::*` 4 支，26 filtered out）。
- `search`：`4 passed; 0 failed`（4 支，filtered out 数量因他人并发改 `search/src/lib.rs` 由 18 变 22）。
- 退出码：**0**（GREEN）。

## 5. 注入反证

方法：字节级精确替换 + SHA256 校验（`_t943_inject.py`，注入→测→还原→比对→重跑）。`cargo test` 默认 fail-fast，故加 `--no-fail-fast` 让两 crate 都跑。

| crate | 注入点（`lib.rs`，fmt 后字面量已合并为单行） | 注入 | 结果 |
|---|---|---|---|
| `attendance_core_entity` | `deleted: true })` → `deleted: false })`（仅第一处） | 常量 true 改 false | 仅 `id_deleted_row_literal_passes_handler_values` FAILED，panic `…形状不认识：id, deleted: false`；其余 3 支 ok |
| `search` | `deleted: n > 0 })` → `deleted: n != 1 })` | 影响行数判据改错 | 仅 `id_deleted_row_literal_passes_handler_values` FAILED，panic `…形状不认识：id, deleted: n != 1`；其余 3 支 ok |

- 两处均实现**精确红**：只有钉字面量的契约失败，另 3 支仍绿，证明契约可被证伪、非恒真。
- SHA256：注入前后还原字节一致（attendance 还原后 `0DB0D86B7227B56F7B5F94F6BF3E8C49699EF6953B431451CE0005FDBADD559E`；search 因他人并发改 `search/src/lib.rs`，该次注入前后 SHA 各自相等、还原后仍相等）。还原后重跑均恢复 4/4 GREEN。

教训：①初版注入 `deleted: n >= 0` 触发 `-D unused-comparisons`（usize 恒真）编译失败 EXIT=2，改用 `n != 1`。②python subprocess 用 shell 字符串会 EOF 引号错误，改参数列表 `shell=False`。③fmt 会把多行字面量合并成单行，注入 needle 需在最终代码上重跑确认。

## 6. 门禁

| 项 | 结果 |
|---|---|
| `cargo fmt -p attendance_core_entity -p search -- --check` | EXIT=0 |
| `cargo fmt --all -- --check` | EXIT=1，但 diff 全在他人并发的 `personal_extend/src/dto/write_receipt.rs:34/42/48/65/72`、`personal_extend/src/lib.rs:2`（非本轮改动，未介入） |
| `cargo check --workspace --all-targets` | EXIT=0（含他人并发改动也能编译） |
| `python3 scripts/field_inventory_snapshot.py --check` | EXIT=0，`unused_columns=46` 无漂移（handlers=685 selects=539 serialized_keys=81 unbacked_keys=97 unparsed=174） |
| `python3 scripts/check_openapi_up_to_date.py` | EXIT=0（2 文件一致） |
| `python3 scripts/check_generated_tests_up_to_date.py` | EXIT=0（66 产物 / 1871 tokio 测试，下限 1200） |
| `python3 scripts/check_generated_artifacts_up_to_date.py` | **EXIT=1（未验证）**：`generate_parity_tests 导入失败（判据自检）：f-string: unmatched '(' (gen_mcp_tools.py, line 708)`。根因是 `oa4rust/backend/scripts/gen_mcp_tools.py:708` 他人并发改坏的 f-string 嵌套单引号（`lines.append(f'        path_params: &[{", ".join(f'"{p}"' for p in path_params)}],')`），非本轮改动范围，如实记录。 |
| `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0（58 solutions，失效 0） |

- 本机 `cargo test` 全 crate 仍受 printpdf MinGW `export ordinal too large: 78491` 既有链接问题影响，故目标 crate 测试在容器内执行（既有环境问题，非本轮引入）。

## 7. 剩余清单（其它 crate 的 `id+deleted` 手写回执，未在本轮范围）

待后续批次逐 crate 取证后收敛（仅列双键 `id+deleted` 回执，单键 `{"id":...}` 创建回执与 `deleted+count` 异形不在 C3 口径）：

| crate | 位置 | 形态 |
|---|---|---|
| `attendance_assemble_control` | `lib.rs:4275-4276`、`4317-4318` | `id.to_string()` + 常量 `true`（另有 `:447` 单键 `deleted` 回执，非 C3） |
| `processplatform_service_processing` | 多处 | 异形（scope/bundle/deleted、value/deleted 等），需逐处取证判断是否属 C3 双键口径 |

已在前批收敛完成、本轮确认无残留的 crate：`processplatform_assemble_surface`（t941/t942）、`cms_assemble_control`、`hotpic_assemble_control`、`general_assemble_control`、`file_assemble_control`（均已有同形 DTO）。

## 8. 结论

t943 在 `attendance_core_entity`、`search` 两 crate 完成 C3 `IdDeletedRow` DTO + 4 支契约，容器 `oa4rust-t115-rust` 内 GREEN 4/4 实测，并完成每 crate 一次注入臂精确红 + SHA256 还原零漂移 + 还原后重跑 GREEN。目标 crate fmt / check --workspace --all-targets / 四份 snapshot / docs-integrity 均通过；`gen_artifacts` 因他人并发改坏的 `gen_mcp_tools.py:708` 判据自检失败（未验证、非本轮引入），全 workspace fmt 的 diff 亦全在他人并发的 `personal_extend`。本轮未碰 `.local.keys`、未做 git 操作。
