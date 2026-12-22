# C3 `count,data` 的 total 子集：逐处取证 + cms 的 `TotaledListRow`（T952）

- 日期：2026-12-21
- 范围：`oa4rust/backend/crates/cms_assemble_control`（`src/lib.rs`、新增 `src/dto/totaled_list_row.rs`、`src/dto/mod.rs`）
- 未 git 操作，未碰 `.local.keys`。

## 1. 逐处取证（全仓，排除 tests/、dto/、`*test*.rs`）

扫描口径与 t928 相同：深度感知地截取 `Map::from_iter([...])` / `json!({...})` 块，键集恰好 `{count, data}` 的才计入。
脚本（只读，未入库）：`C:\Users\user\AppData\Local\Temp\opencode\scan_count_data.py`。

| # | file:line | count 来源（类型） | data 来源 | 判定 |
|---|---|---|---|---|
| 1 | `attendance_assemble_control/src/lib.rs:7344` | 服务端 `COUNT(*)`，同过滤条件（`i64`） | 分页 rows 逐行映射 `v2_appeal_row` | 混合：total ≠ 当前页长度 |
| 2 | `attendance_assemble_control/src/lib.rs:7454` | 同上（`i64`） | 同上 | 混合 |
| 3 | `cms_assemble_control/src/lib.rs:379` | 服务端 `count_sql` 的 `COUNT(*)`（`i64`） | 全量行 `row_to_json` | 条目总数 |
| 4 | `cms_assemble_control/src/lib.rs:476` | 同上（`i64`） | 同上 | 条目总数 |
| 5 | `cms_assemble_control/src/lib.rs:9264` | `names.len() as i64`（内存列表长度） | `names: Vec<Value>` | 条目总数（内存算） |
| 6 | `express/src/lib.rs:111` | `companies.len() as i64` | `companies: Vec<Value>` | 纯子集（异名变量） |
| 7 | `express/src/lib.rs:216` | `subscribes.len() as i64` | `subscribes: Vec<Value>` | 纯子集（异名变量） |
| 8 | `organization_assemble_express/src/endpoints.rs:62` | 参数 `count: usize`（`#[allow(dead_code)]` 辅助函数） | 参数 `data: Vec<Value>` | 参数 total，由调用方决定 |
| 9 | `processplatform_assemble_surface/src/u2_support.rs:958` | 参数 `total.into()`（分页 total） | 参数 `data: Vec<Value>` | 参数 total；信封同时带 `ActionResult.count=total` |

> 同键但带额外键的 6 处不属本族：`attendance:7970 {exportFlag,count,data}`、`calendar_core_entity:868 {calendarId,…}`、
> `cms:9403 {count,page,size,data}`、`cms:10655 {keyword,…}`、`control/unit:96 {count,size,data}`、
> `organization_assemble_express:598 {count,page,size,data}`。

## 2. 决定：只收 cms（3 处），其余拆并保留

- 同一 crate ≥3 处的只有 `cms_assemble_control`（379 / 476 / 9264）。三处语义一致：**count 是条目总数，data 是条目数组**；
  379/476 来自服务端 `COUNT(*)`，9264 来自内存列表长度，但都不由 DTO 从 data 重算。
- 因此新建 per-crate `TotaledListRow { count: i64, data: Vec<Value> }`，**不复用** `DataListRow`：后者的契约是
  `count = data.len()`，把 total 塞进去会让既有契约失真（例如分页时 total 可大于当前页长度）。
- 其余 6 处低于门槛或语义不同，本轮不改：
  - attendance 2 处：分页 total，`count` 与当前页 data 长度本来就不同；
  - express 2 处：纯子集，但 data 变量名不同（`companies`/`subscribes`），要复用 `DataListRow` 得先改名，属纯整形，留待后续；
  - organization_assemble_express 1 处、processplatform_assemble_surface 1 处：count 是入参 total，信封语义由调用方决定。

## 3. DTO 与契约（`cms_assemble_control/src/dto/totaled_list_row.rs`）

- `TotaledListRow { pub count: i64, pub data: Vec<Value> }`，只 `Serialize`；handler 写字面量构造（字段清单工具只把字面量构造计入键，t885 口径）。
- 4 个契约测试：
  1. `serializes_exactly_two_keys`：键恰 `count`/`data`（字母序）、count 为整数、data 为数组，并用 `serialized_keys` 校验默认值。
  2. `keeps_element_shape_and_count_not_derived`：data 元素形状原样（对象/标量/null）；count=42 配 3 元素，序列化后仍是 42
     —— 证明 count 不被 data 长度改写（与 `DataListRow` 的分界）。
  3. `used_exactly_once_per_handler`：lib.rs 里字面量总数 = 3，`FAMILY` 每个函数恰 1 次，且不残留手写 `"count"`/`"data"` 映射。
  4. `literal_keeps_server_total`：逐处归一化字面量必须等于 `["count, data", "count, data", "count: names.len() as i64, data: names"]`。

替换点：`list_from_table`（:379）、`list_from_table_filtered`（:476）、`document_u2_fields`（:9264）→
`serde_json::to_value(TotaledListRow { … }).expect(…)`，响应 JSON 键与值不变。

## 4. 注入反证（改坏行为 → 精确红 → 还原 SHA 一致）

把 `list_from_table` 的第一处 `TotaledListRow { count, data }` 注入成 `{ count: count + 1, data }`：

```
test dto::totaled_list_row::dto_contract_tests::totaled_list_row_literal_keeps_server_total ... FAILED
assertion `left == right` failed: 第 1 处 TotaledListRow 字面量必须保留原 count 来源并交 data，实际：count: count + 1, data
  left: "count: count + 1, data"
 right: "count, data"
```

（先试过 `count: data.len() as i64`：它会让 `count` 变量未使用，在 `-D warnings` 下变成编译失败而非断言红，
所以改用 `+1` 这一种，得到契约测试的精确断言。）

还原后 `crates/cms_assemble_control/src/lib.rs` SHA256 前后一致：

```
7FDC5B9ABB9ACEDDF7E2228DB7B6EB583C97A18D0891E8F31B31668B2E31E73B
```

## 5. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 32.50s` |
| `cargo test -p cms_assemble_control`（带 `DATABASE_URL`） | 0 | lib **440 passed / 0 failed / 4 ignored**；6 组集成测试全 0 failed |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)` |
| `python scripts/entity_nullability_audit.py --check` | 0 | 3 条已登记 [A] 项，无新增 |
| `python scripts/row_type_audit.py --check` | 0 | 3 条已登记候选，无新增 |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 0 | 失效 0；tracked 7717 |

### 测试环境说明

- 独占 PostgreSQL：容器 `oa4rust-t952-pg`（`postgres:16-alpine`，回环 `127.0.0.1:55462`，库 `oa4rust`，占位口令）；
  `DATABASE_URL=postgres://postgres:postgres@127.0.0.1:55462/oa4rust`，仅经环境变量注入。
- 主二进制在本机 Windows（GNU 工具链）链接 `printpdf` 失败（`export ordinal too large`），与本次改动无关，无法用
  `cargo run -- --migrate-only` 建表；改为临时 `shared_db` 集成测试调用 `shared::migrate::run_migrations`（applied=126）
  初始化基础库，跑完即删，未留文件。
