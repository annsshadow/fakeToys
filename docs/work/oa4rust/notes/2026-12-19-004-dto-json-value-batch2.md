# P1-1 字段吞噬第二批：Json<Value> 行映射 → typed DTO（t346）

- 日期：2026-12-18
- 任务：t346（P1-1 C3 第二批，接 t338 的 dto/invoice.rs、dto/draft.rs）
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`（默认快照 crate）
- 不改：其它 crate、生成器、parity

## 1. 候选表（t338 剩余 + 快照复筛）

| handler | 文件:行 | 形状 | 为何是 Json<Value> | 本批 |
|---|---|---|---|---|
| `preview_surface` | `surface.rs:112` | SELECT 5 列 → 3 键，含计算字段 | `preview_url` 由路径 id 拼、`html` 由 content 二次解析 | **收敛** `SurfacePreviewRow` |
| `form_v2_lookup_workorworkcompleted_workOrWorkCompleted` | `form.rs:54` | 混合：一条分支返回表单定义 Value，回退分支手写 3 键 | 回退分支的 3 键 == 既有 `IdTimeRow` | **复用** `IdTimeRow` |
| `data_work_id` | `data.rs:623` | SELECT 1 列 → 1 键 | JSONB 文本解析后还要归一成对象 | **收敛** `DataWorkRow` |

## 2. 形状与契约

- `SurfacePreviewRow`（`dto/surface.rs`）：
  - 键 `id / preview_url / html`（legacy 是 snake_case，**不加** `rename_all`）。
  - 来源不同且分开断言：`id` 取**行**的 id 列（PRIMARY KEY，非空）；`preview_url = format!("/preview/{}", 路径参数)`；`html` 取 `content` 解析出的 `html` 字段，解析失败/无该字段 → 固定占位 `"<div>Process Platform Preview</div>"`（字符串 Value）。
  - handler 返回类型 `ActionResult<Value>` → `ActionResult<SurfacePreviewRow>`。
- `DataWorkRow`（新建 `dto/data.rs`）：
  - 键 `data`；`x_data.data` 是 JSONB 文本，解析成功且为对象才下发，否则 `{}`（legacy 先 `unwrap_or(Null)` 再 `is_object()` 归一）。
  - `Default` 必须是 `{"data": {}}`（`serde_json::Value` 的默认值是 Null，与运行时语义不符，故手写）。
- `form_v2_lookup_...` 回退分支：`IdTimeRow::from_row(&row)` 后 `serde_json::to_value`，键集/值/顺序与旧手写 map 完全一致；早期分支仍返回表单定义 `Value`（混合形状不变）。

## 3. RED → GREEN

RED（把 `preview_url` 临时改成 `#[serde(rename = "previewUrl")]`，随后还原、SHA256 一致）：
```
assertion `left == right` failed: 键集必须与 legacy 完全一致
  left: ["html", "id", "previewUrl"]
 right: ["html", "id", "preview_url"]
test result: FAILED. 0 passed; 1 failed
```
GREEN（容器内，Windows 因 printpdf 链接上限无法跑测试）：
`cargo test --release -p processplatform_assemble_surface --lib dto_contract_`
→ `test result: ok. 58 passed; 0 failed`（t338 的 56 条 + 本批新增 `dto_contract_surface_preview_shape`、`dto_contract_data_work_shape`）。

## 4. 快照前后数字

| 指标 | 前 | 后 | 说明 |
|---|---|---|---|
| handlers | 692 | 692 | 无新增/消失条目 |
| selects | 546 | 546 | |
| serialized_keys | 81 | 81 | |
| unbacked_keys | 102 | 101 | `preview_surface` 的 `html` 现在有行来源背书 |
| unused_columns | 65 | 65 | |
| unparsed | 154 | 155 | +1：新 helper `surface_preview_html` 无自身数据面（带 reason） |

快照文件 diff：8 insertions / 6 deletions（`preview_surface`、`data_work_id` 两条 handler 与 `dto/data.rs` 文件登记）。
`field_inventory --check` exit 0。

## 5. 命令与退出码

| 命令 | exit |
|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0 |
| `cargo +1.100.1 fmt -p processplatform_assemble_surface -- --check` | 0 |
| 容器内 `cargo test --release -p processplatform_assemble_surface --lib dto_contract_` | 0（58 passed） |
| `python scripts/field_inventory_snapshot.py --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未 git add/commit/push；未碰 `.local.keys`。
