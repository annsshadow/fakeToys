# C3 `id,value` 族聚类与收敛（T934）

- 日期：2026-12-21
- 范围：`oa4rust/backend/crates/processplatform_service_processing`（新的 `src/dto/{mod.rs,id_value_row.rs}`、`src/lib.rs`、`src/u2.rs`）
  + 顺带复用：`oa4rust/backend/crates/cms_assemble_control`（`src/lib.rs` 一处、`src/dto/id_saved.rs` 契约）
- 口径（captain 已定）：per-crate DTO，不扩大 shared。未 git 操作，未碰 `.local.keys`。

## 1. `id,value` 15 处逐处聚类（`u2.rs`）

| # | 行 | 构造 | id 来源 | value 来源 | 聚类 |
|---|---|---|---|---|---|
| 1 | 296 | `json!({ "id": id, "value": data })` | handler 局部 | **数据**（`x_data` 解析出的 JSON） | 异形，保留手写 |
| 2 | 318 | `{ "id": id, "value": true }` | handler 局部 | 常量 true | A |
| 3–11 | 1160,1270,1295,1327,1448,1602,1623,1786,1811 | 同上 | handler 局部 | 常量 true | A（9 处） |
| 12 | 1845 | `{ "id": rid, "value": true }` | handler 局部（变量名 `rid`） | 常量 true | A′（同形，id 变量名不同） |
| 13–14 | 2439,2499 | `{ "id": id, "value": true }` | handler 局部 | 常量 true | A（2 处） |
| 15 | 2546 | `{ "id": work, "value": true }` | handler 局部（变量名 `work`） | 常量 true | A′ |

**A + A′ 合计 14 处**：`id` 是 handler 局部值（参数或刚写入行的 id，可能是 `id`/`rid`/`work` 三种变量名），
`value` 恒为**常量 true**，没有 NULL 语义（id 是 `String`，非空由调用方保证；value 是布尔）。
#1 的 `value` 是数据，**不属于本族**，保留手写（note 里写明）。

## 2. 收敛

- DTO：`IdValueRow { id: String, value: bool }`（`Serialize`），字面量构造 `IdValueRow { id: id, value: true }`
  （`rid` / `work` 两处写 `id: rid` / `id: work`）。
- 14 处 `ok(json!({ "id": …, "value": true }))` → `ok(serde_json::to_value(IdValueRow { … }).expect(…))`。
- 契约 4 支：键恰 `id`/`value` 且布尔、false 仍是布尔、字面量总数恰 14、逐处归一化形态 ∈
  `{id: id, value: true, id: rid, value: true, id: work, value: true}`。

## 3. 注入反证

把 `u2.rs` 第一处 `IdValueRow` 里的 `value: true` 注入成 `value: false`：

```
test dto::id_value_row::dto_contract_tests::id_value_row_literal_passes_handler_id_and_true ... FAILED
第 1 处 IdValueRow 字面量形状不对：id: id, value: false
```

二进制往返还原后 `u2.rs` SHA256 前后一致：
`F39C4188F38A6CDEAD4BF85DEAED7A7FC9E49705227FE1E884A32DA92E4117D0`。

## 4. 顺带核对：`id,name,enabled` ×7、`id,saved` ×7、`id,created` ×5 与已立 DTO

- `id,saved` ×7：**发现一处同形未复用** —— `cms_assemble_control/src/lib.rs` 的
  `categoryinfo_ext_content_save_u3` 手写 `{id: category_id, saved: true}`，而同一 crate 已有 `IdSaved`。
  已改用 `serde_json::to_value(IdSaved { id: category_id, saved: true })`，并把该 handler 加进
  `id_saved.rs` 的 `FAMILY`（5 → 6）；字面量判据从单一 `id, saved` 扩成**两种逐字形态的白名单**
  （`id, saved` 与 `id: category_id, saved: true`），不是放宽成任意。`cms id_saved` 契约 **4 passed**。
  其它 crate 的 `id,saved` 属 per-crate 口径，不在本轮。
- `id,created` ×5：分布 attendance_assemble_control / general / personal_extend / search；
  `IdCreated` 在 `cms_assemble_control`，**没有同 crate 未复用**的位点。
- `id,name,enabled` ×7：没有已立的同形 DTO，留待后续。

## 5. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 36.19s` |
| `cargo test --no-fail-fast -p processplatform_service_processing --lib` | 1 | **273 passed / 8 failed / 27 ignored**；8 条全是 `t210_null_row_tests`：`admin 连接: ConnectionRefused(10061)` ⇒ 本机无 PostgreSQL |
| `cargo test -p processplatform_service_processing --lib id_value_row` | 0 | 4 passed |
| `cargo test -p cms_assemble_control --lib id_saved` | 0 | 4 passed |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)` |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

> field_inventory 此前一单里的外部漂移（`work_u2_v3_retract`）已由并行成员按现量更新，本轮四份 snapshot 全 0 漂移。
