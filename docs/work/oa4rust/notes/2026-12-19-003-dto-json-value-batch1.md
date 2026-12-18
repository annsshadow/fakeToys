# P1-1 字段吞噬第一批：Json<Value> 行映射 → typed DTO（t338）

- 日期：2026-12-18
- 任务：t338（路线图 round2 P1-1 第一批）
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`（默认快照 crate）
- 不改：其它 crate、生成器、parity

## 1. 候选表（来自修好的快照，不整份打印）

筛选口径：`route_handler=true`、有 SELECT、手写 `Map::from_iter` 且同一函数内有 `row.get`（用词法器扫出 `Map : : from_iter` + `row . get`），再按 `row.get` 次数排序。

| handler | 文件:行 | row_columns | serialized_keys | 为何是 Json<Value> |
|---|---|---|---|---|
| `attachment_u2b_invoice_info` | `crates/.../attachment.rs:703` | 16 | 2 | `SELECT id, number, date, amount::double precision AS amount, status, xperson, xname, xextension` 后手写 8 键 `Map::from_iter`，返回 `Json<ActionResult<Value>>` |
| `draft_id` | `crates/.../draft.rs:214` | 7 | 0 | `SELECT xid, xtitle, xprocess, "xprocessName", "xcreateTime", "xupdateTime", "xdata"` 后手写 7 键 map（`xdata` 还要二次 JSON 解析） |
| `form_v2_lookup_workorworkcompleted_workOrWorkCompleted` | `crates/.../form.rs:54` | 5 | 3 | 混合形状：一条分支直接返回表单定义 Value，另一条回退 parity 表时手写 3 键 map |
| `preview_surface` | `crates/.../surface.rs:112` | 3 | 2 | 3 键 map，其中 `preview_url`/`html` 是计算值 |
| `data_work_id` | `crates/.../data.rs:623` | 1 | 1 | 单键 `{data: ...}` |

## 2. 选了什么

本批收敛 2 个（无损、纯行映射）：

1. **`InvoiceInfoRow`**（新 `src/dto/invoice.rs`）：`attachment_u2b_invoice_info` 的响应改为 `ActionResult<InvoiceInfoRow>`。
2. **`DraftRow`**（新 `src/dto/draft.rs`）：`draft_id` 的响应改为 `ActionResult<DraftRow>`。

未选与理由：
- `form_v2_lookup_...`：两条成功分支形状不同（一条直接返回表单定义 Value），只收敛回退分支收益小、语义混杂。
- `preview_surface`：`preview_url` 由 id 计算、`html` 由 content 二次解析，不是纯行映射；DTO 会把计算塞进 `from_row`，契约测试也只能断言部分字段。
- `data_work_id`：单键，收敛收益低。
- 排除：`attachment_u2b_online_info` 看着像 Json<Value>，实际 `attachment` 值是 `u2_att_json(&r)` 这个 shaper 的动态输出（不是手写键集），要收敛得先把 shaper 全量类型化——本批明确排除。
- 排除：SeaORM `Model → JSON` 的 `Map::from_iter`（字段由实体 derive 决定，不是 SQL Row 映射）不在本批。

## 3. 形状差异与 NULL 语义

两个 DTO 的键集与旧 map **逐键一致**（顺序也一致，虽然 JSON 对象顺序无语义）：

- `InvoiceInfoRow`：`id/number/date/amount/status/person/name/extension`。
  - 文本列：`row.get::<_, Option<String>>(...).unwrap_or_default()`，NULL → `""`。
  - `amount`：旧代码 `Number::from_f64(amount).unwrap_or(0)`，DTO 用 `serde_json::Number` 字段保留同一语义（NaN/Infinity → 0；若直接存 f64，serde 会把非有限值序列化成 null，形状就变了）。
- `DraftRow`：`id/createTime/updateTime/data/title/process/processName`。
  - 文本列 NULL → `""`。
  - `data`：`xdata` 的 JSON 文本能解析就下发对象，NULL/坏 JSON → `{}`（旧行为是 `unwrap_or_else(|| Value::Object(Map::new()))`，不是 null）。
  - `Default` 手写实现：`serde_json::Value` 的默认值是 `Null`，与运行时 NULL 语义（`{}`）不一致，故显式实现。

## 4. 契约测试

每个 DTO 3 条（`dto_contract_*`）：
1. serde 键集 == SELECT 别名（经 `legacy_key` 归一化，覆盖 `xperson→person` 这类 legacy 改名）。
2. `from_row` 读的列 == DTO 字段（只扫 from_row 函数体，避免注释里的 `row.get` 字样污染）。
3. NULL 语义（文本 NULL→""、`amount` 非有限→0、`data` 无法解析→`{}`）。

命令（Linux 容器，Windows 因 printpdf 链接上限无法跑测试）：
`cargo test --release -p processplatform_assemble_surface --lib dto_contract_`
→ **test result: ok. 56 passed; 0 failed**（含本批新增 6 条）。

## 5. 快照前后数字

| 指标 | 前 | 后 |
|---|---|---|
| handlers | 692 | 692 |
| selects | 546 | 546 |
| serialized_keys | 81 | 81 |
| unbacked_keys | 102 | 102 |
| unused_columns | 65 | 65 |
| unparsed | 154 | 154 |

快照文件 diff：仅 `files` 列表新增 `dto/draft.rs`、`dto/invoice.rs` 两行（该字段不参与比对）。`field_inventory --check` exit 0。
