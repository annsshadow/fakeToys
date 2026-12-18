# P1-1 C3 字段吞噬第四批：换 crate 到 cms_assemble_control（t356）

- 日期：2026-12-18
- 任务：t356（C3 第四批；前三批在 processplatform_assemble_surface）
- 范围：`oa4rust/backend/crates/cms_assemble_control`、`oa4rust/backend/field_inventory.cms_assemble_control.snapshot.json`
- 不改：其它 crate、生成器、parity

## 1. 字段清单的 crate 覆盖（先读懂再动手）

- 工具：`oa4rust/backend/scripts/field_inventory_snapshot.py`，支持 `--source` / `--snapshot` / `--crate`；`--crate` 会推导默认的 source（`crates/<crate>/src`）与 snapshot（`scripts/field_inventory.<crate>.snapshot.json`，不存在则 backend 根目录的同名文件）。
- 快照：`oa4rust/backend/field_inventory.cms_assemble_control.snapshot.json` 已入库，CI 在 `oa4rust-ci.yml`（`--snapshot field_inventory.cms_assemble_control.snapshot.json`）里跑 `--check` 与 `--self-test`。
- 契约测试风格：`crates/processplatform_assemble_surface/src/dto/contract.rs` 与 cms 的 `dto/contract.rs` 同构（`serialized_keys` / `select_aliases_all` / `row_get_columns` / `function_body`）。

可复现命令：`cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check --crate cms_assemble_control`

## 2. 候选与选型

`queryview_search`（`crates/cms_assemble_control/src/lib.rs:8004`）里有 4 处同形手写行映射：

| 行族 | SELECT | legacy 键 |
|---|---|---|
| designList | `x_process_surface(id, name, category)` | id/name/category |
| viewList | `x_query_view(id, name, query_type)` | id/name/category（query_type 映射到 category） |
| processList | `x_process_definition(id, name, category)` | id/name/category |
| personList | `x_org_person(id, name, COALESCE(unit_id,'') AS category)` | id/name/category + 计算 unitName |

选型：新建 `QueryviewSearchRow { id, name, category }`，四处复用（形状稳定、复用 ≥2），personList 的 `unitName` 是计算字段，仍在 handler 里解析后追加。

## 3. 改动

- 新 `crates/cms_assemble_control/src/dto/queryview_search_row.rs`（DTO + `from_row` + 5 条契约测试）。
- `dto/mod.rs` 注册模块；`lib.rs` 引入 DTO。
- `queryview_search` 四处映射改为 `serde_json::to_value(QueryviewSearchRow::from_row(row))`。
- 视图族 SQL 改为 `query_type AS category`：前端拿到的仍是 `category` 键，SQL 别名让「列 → 响应键」的关系显式，且不再需要单独的 x_query_view 读法。
- person 族的键顺序保持 `id/name/category/unitName`（DTO 先序列化，再 `Map::insert` 追加）。

键集/顺序/NULL 语义：
- `id`：裸 `row.get::<_, String>("id")`（NULL 会 panic，与 legacy 完全一致，不偷偷放宽成 Option）；
- `name` / `category`：`Option<String>` → NULL 为 `""`；
- `unitName`：unit_id 批量解析 `x_org_unit.name`，空/软删 → `""`（t188 既有逻辑，未改）。

## 4. RED → GREEN

RED（把 `category` 临时 `#[serde(rename = "categoryX")]`，随后还原、SHA256 一致）：
```
assertion `left == right` failed: DTO 键集必须与 legacy 一致
  left: ["categoryX", "id", "name"]
 right: ["category", "id", "name"]
```
GREEN（容器内，Windows 因 printpdf 链接上限无法跑测试）：
`cargo test --release -p cms_assemble_control --lib dto_contract_`
→ `test result: ok. 24 passed; 0 failed; 0 ignored; 383 filtered out`

## 5. 快照前后指标

| 指标 | 前 | 后 |
|---|---|---|
| handlers | 282 | 282 |
| selects | 166 | 166 |
| serialized_keys | 131 | 131 |
| unbacked_keys | 238 | 238 |
| unused_columns | 101 | 101 |
| unparsed | 497 | 497 |

快照文件 diff：1 insertion / 2 deletions —— `files` 列表新增 `dto/queryview_search_row.rs`，`queryview_search.select_columns` 移除 `query_type`（它现在以 `category` 别名投影）。surface 默认快照不变（`--check` exit 0）。

## 6. 命令与退出码

| 命令 | exit |
|---|---|
| `cargo +1.100.1 check -p cms_assemble_control --all-targets` | 0 |
| `cargo +1.100.1 fmt -p cms_assemble_control -- --check` | 0 |
| 容器内 `cargo test --release -p cms_assemble_control --lib dto_contract_` | 0（24 passed） |
| `python scripts/field_inventory_snapshot.py --check`（surface） | 0 |
| `python scripts/field_inventory_snapshot.py --check --crate cms_assemble_control` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未 git add/commit/push；未碰 `.local.keys`。
