# P1-1 C3 字段吞噬第三批：helper 元素 DTO + 可用性响应 DTO（t350）

- 日期：2026-12-18
- 任务：t350（C3 第三批，接 t346 / commit c3ba554f0）
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`
- 不改：其它 crate、生成器、parity

## 1. 候选表（surface crate 复筛）

用词法器在 `crates/processplatform_assemble_surface/src` 里重扫「route handler + 手写 `Map::from_iter` + `row.get`」：**0 条**（前两批已收敛完）。剩下的 Json<Value> 端点都是 envelope/计算字段（`attachment_u2b_online_info` 的 attachment 是 shaper 动态输出、`snap_u2_download` 的 fileName 是插入值），把它们改成 struct literal 会让字段清单工具**失去**这些键（工具只认 `Map::from_iter` / `json!` / 返回类型里的 DTO），unbacked 会「假下降」——按任务约束不这么做。

因此本批选两个**仍能被工具归因**的行映射：

| 目标 | 文件:行 | 形状 | 为何可无损收敛 |
|---|---|---|---|
| `filter_attr_options` 的元素 | `guards.rs:200` | SELECT v/n/c → 对象 {value,name,count} | 元素改成 `FilterAttributeOption`（带 `from_row`），外层 `Value::Array` 不变 |
| `attachment_u2_id_available` | `attachment.rs:47` | SELECT xstorage/xlength → {id(路径), available(计算)} | `AttachmentAvailableRow::from_row(row, path_id)`，available 内联两个 `row.get` |

## 2. 形状与契约

- `FilterAttributeOption { value, name, count }`（新建 `dto/filter.rs`）：键集与顺序同 legacy；`value` / `name` 文本 NULL → ""，`name` 在名称列为空时回退 value；`count` 为 i64。`filter_attr_options` 仍返回 `Value::Array`（20 个调用点的外层键集不变），只是元素由 DTO 序列化。
- `AttachmentAvailableRow { id, available }`（`dto/attachment_available.rs`，单独成文件以免污染 `dto_contract_attachment` 对 `dto/attachment.rs` 的全文件列扫描）：`id` 来自路径参数（与 legacy 一致），`available = storage 非空 && length >= 0`，NULL 分别按空串/0 处理。

## 3. RED → GREEN

RED（把 `FilterAttributeOption.value` 临时 `#[serde(rename = "v")]`，随后还原、SHA256 一致）：
```
assertion `left == right` failed: 键集必须与 legacy 完全一致（value, name, count）
  left: ["count", "name", "v"]
 right: ["count", "name", "value"]
test result: FAILED. 0 passed; 1 failed
```
GREEN（容器内，Windows 因 printpdf 链接上限无法跑测试）：
`cargo test --release -p processplatform_assemble_surface --lib dto_contract_`
→ `test result: ok. 60 passed; 0 failed`（t346 的 58 条 + 本批 `dto_contract_filter_attribute_option_shape`、`dto_contract_attachment_available_shape`）。

## 4. 快照前后数字

| 指标 | 前 | 后 | 说明 |
|---|---|---|---|
| handlers | 692 | 692 | |
| selects | 546 | 546 | |
| serialized_keys | 81 | 81 | |
| unbacked_keys | 101 | 97 | −4：filter 元素 3 键 + available 1 键现在由 `from_row` 的字段行背书（不是隐藏） |
| unused_columns | 65 | 65 | |
| unparsed | 155 | 155 | |

快照文件 diff：5 insertions / 8 deletions（`filter_attr_options`、`attachment_u2_id_available` 两条 + `dto/filter.rs`、`dto/attachment_available.rs` 文件登记）。

## 5. 命令与退出码

| 命令 | exit |
|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0 |
| `cargo +1.100.1 fmt -p processplatform_assemble_surface -- --check` | 0 |
| 容器内 `cargo test --release -p processplatform_assemble_surface --lib dto_contract_` | 0（60 passed） |
| `python scripts/field_inventory_snapshot.py --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 下一步

surface crate 的完整 handler DTO 候选已收敛完。全仓仍有 **319** 个「route handler + 手写 map + 行读取」候选（最多的是 `cms_assemble_control/src/lib.rs` 的 `queryview_search` 28 处、`attendance_assemble_control` 的 `attendancedetail_filter_list` 19 处、`processplatform_service_processing` 的 `get_process` 17 处）。建议下一批换 crate，并为该 crate 建独立字段清单快照（否则 `field_inventory --check` 看不见收益）。

未 git add/commit/push；未碰 `.local.keys`。
