# C3 ppsp 剩余 id,deleted 与异形收敛（t961）

- 日期：2026-12-21
- 任务：t961（attempt 2，id `dc829aad-7c17-40b1-9c7a-09d0ade5ebdb`；attempt 1 作废）。
- 纪律：不碰 `attendance_assemble_control`（t949 aug-oc 在改）、不碰 `.local.keys`、未做 git 操作。

## 1. 取证结论先行：同形 0 处剩余，任务描述的「约 2 处」基于旧快照

任务背景称「t941 后 processplatform_service_processing 剩余 id,deleted 约 2 处」。**本轮全量取证后确认：u2.rs 里 `{"id", "deleted"}` 双键同形已由 t941 全部收敛为 `IdDeletedRow {`，当前 0 处剩余。**

证据：grep `IdDeletedRow` 在 `u2.rs` 命中 import（`:19`）+ 3 处使用：

| 位置 | 形态 | deleted 来源 |
|---|---|---|
| `u2.rs:737` | `IdDeletedRow { id, deleted: true }` | 常量 `true`（`u4_actor_of` 取到 actor 且 `n>0` 才走到成功返回，否则 `biz_err` 提前返回） |
| `u2.rs:775` | `IdDeletedRow { id, deleted: n > 0 }` | 软删 UPDATE `x_attachment` 影响行数 `n > 0` |
| `u2.rs:811` | `IdDeletedRow { id, deleted: n > 0 }` | 软删 UPDATE `x_attachment` 影响行数 `n > 0` |

`src/dto/id_deleted_row.rs`（t941 建）的 4 支契约 `used_once_per_site` 断言 `SOURCE.matches("IdDeletedRow {").count() == 3`、`literal_passes_handler_values` 断言 `(constants, from_rows) == (1, 2)`，与现量完全一致。

**因此本轮没有「同形 ≥1 处可复用」的改动可做**——同形已在 t941 收口。本 crate 已有 `IdDeletedRow` DTO，符合「同形 ≥1 处且已有 DTO 直接复用」的前置（复用对象已在位），本轮价值落在：① 异形逐条取证定性；② 补齐 t941 因本机 printpdf 链接失败而**从未实测**的 4 支契约 GREEN + 注入反证（见 §3）。

## 2. 异形逐条写明（均非 C3 双键口径，不套 IdDeletedRow）

全 crate grep `deleted` 与 `json!({ "id":` 交叉比对，剩余 5 处带 `deleted` 的手写 JSON 回执，逐处定性如下（**键集/类型与 `{"id","deleted"}` 不同，C3 口径不适用，本轮不改**）：

| 位置 | 原文字面量 | id 来源 | deleted 来源 | 为何不改 |
|---|---|---|---|---|
| `u2.rs:560` | `json!({ "scope": scope, "bundle": bundle, "deleted": true })` | 无 id；键是 `scope`/`bundle`（路径/查询参数） | 常量 `true`（`n==0` 提前 `biz_err("data not exist")` 返回后才成功） | `data_delete_whole` 回执是 `scope+bundle+deleted` 三键语义，不是 `id+deleted` 两键；套 DTO 会丢 scope/bundle 键 |
| `u2.rs:577` | `json!({ "scope": scope, "bundle": bundle, "deleted": true })` | 无 id；键是 `scope`/`bundle` | 常量 `true`（先 `data_row_exists` 校验，UPDATE 后成功返回） | 同上，`data_delete_key` 三键回执 |
| `u2.rs:1946` | `json!({ "value": true, "deleted": n as i64 })` | 无 id；首键是 `value:true` | `DELETE FROM x_record` 影响行数 `n as i64`（**计数，非 bool**） | `deleted` 是 i64 计数；Key 是 `value`，语义为「清理了 n 条」，与 C3 的 bool 删除标记不同 |
| `u2.rs:1966` | `json!({ "value": true, "deleted": n as i64 })` | 无 id；首键是 `value:true` | `UPDATE x_draft SET deleted_at` 影响行数 `n as i64`（计数） | 同上，`touch_delete_draft` 的计数回执 |
| `u2.rs:2515` | `json!({ "work": work, "deleted": n as i64 })` | 无 id；键是 `work`（路径参数） | `DELETE FROM x_draft WHERE work_id=$1` 影响行数 `n as i64`（计数，`n==0` 提前返回） | `work+deleted` 两键但 `deleted` 是 i64 计数且首键是 `work`，非 `id+deleted` bool 回执 |

结论：5 处均为「回执形状不同 + deleted 多为 i64 计数」的异形，强行套 `IdDeletedRow`（`id: String, deleted: bool`）会改变 API 响应结构与字段类型，属破坏性变更，超出 C3 口径。**保持原样，逐条登记，供后续单独评估是否另立 DTO。**

## 3. 契约 4 支 GREEN + 注入反证（补 t941 缺口）

t941 写了 DTO 与 4 支契约但因本机 printpdf MinGW `export ordinal too large: 78491` 链接失败，从未实测。本轮在容器 `oa4rust-t115-rust`（`rust:1.100-bookworm`，挂载 `D:/WORKSPACE/fakeToys`→`/workspace`，`CARGO_NET_OFFLINE=true`，`bash -c` 非 login）内补测：

- GREEN：`cargo test -p processplatform_service_processing --lib id_deleted` → **4 passed / 0 failed / 309 filtered out，EXIT=0**。
- 注入臂：把 `u2.rs:737` 唯一 needle `IdDeletedRow { id, deleted: true }` → `deleted: false`（grep 确认 needle 全文件唯一，count=1）：
  - 仅 `id_deleted_row_literal_passes_handler_values` FAILED，panic `dto/id_deleted_row.rs:81:26: IdDeletedRow 字面量形状不认识：id, deleted: false`；其余 3 支仍 ok。精确红，证明契约可证伪。
- 还原 + 零漂移：
  - 注入前 SHA256 `22270872F73736686B83A32FD2832AB5EA707CBBF6FB8B300AD1D77B9419222C`
  - 还原后 SHA256 `22270872F73736686B83A32FD2832AB5EA707CBBF6FB8B300AD1D77B9419222C`
  - **SHA_MATCH=True**（字节级一致）。
  - 还原后重跑 → **4 passed / 0 failed，EXIT=0**。

## 4. 门禁

| 项 | 结果 |
|---|---|
| `cargo fmt -p processplatform_service_processing -- --check` | EXIT=0 |
| `cargo check --workspace --all-targets` | EXIT=0（Finished dev profile in 1m 29s） |
| 目标 crate test（容器） | EXIT=0，4/4 GREEN（纯逻辑契约，无需数据库） |
| `python3 scripts/field_inventory_snapshot.py --check` | EXIT=0，`unused_columns=46` 无漂移（handlers=685 selects=539 serialized_keys=81 unbacked_keys=97 unparsed=174） |
| `python3 scripts/check_openapi_up_to_date.py` | EXIT=0（2 文件一致） |
| `python3 scripts/check_generated_tests_up_to_date.py` | EXIT=0（66 产物 / 1871 tokio 测试，下限 1200） |
| `python3 scripts/check_generated_artifacts_up_to_date.py` | **EXIT=1（未验证）**：`generate_parity_tests 导入失败（判据自检）：f-string: unmatched '(' (gen_mcp_tools.py, line 708)`。根因 `oa4rust/backend/scripts/gen_mcp_tools.py:708` 他人并发改坏的 f-string 嵌套单引号，非本轮改动范围（与 t943 同一既有问题），如实记录。 |
| `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0（58 solutions，失效 0，tracked 7734，.tmp-* 0） |

- 目标 crate 的 4 支契约是纯逻辑测试（`include_str!` 读源码做形态断言 + serde 序列化断言），**不连数据库**，故无需带库。
- 本机 printpdf MinGW 链接问题为既有环境限制，Rust 测试在容器内执行。

## 5. 结论与结论性变更

- **代码变更：0**。同形已在 t941 收口（0 处剩余），异形 5 处经取证判定不属 C3 口径、保持原样。本轮是「取证 + 验证」闭环，未改产品代码。
- `IdDeletedRow` DTO 与 4 支契约在容器内 **GREEN 4/4 实测**，并完成注入臂精确红 + SHA256 还原零漂移 + 还原后重跑 GREEN，补齐 t941 的实测缺口。
- 门禁除 `gen_artifacts`（他人并发改坏 `gen_mcp_tools.py:708`，非本轮引入）外全部通过；该未验证项与 t943 note 记录的是同一既有问题。
- 未碰 `attendance_assemble_control`、未碰 `.local.keys`、未做 git 操作。
