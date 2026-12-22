# C3 `count,data` 族：聚类并收敛 express 的 7 处纯子集（T928）

- 日期：2026-12-21
- 范围：`oa4rust/backend/crates/express`（`src/lib.rs`、`src/batch_query.rs`、新增 `src/dto/{mod.rs,data_list_row.rs}`）
- 未 git 操作，未碰 `.local.keys`。

## 1. 重新聚类（只读脚本，排除 tests/ 与 dto/ 定义文件）

对每一处 `Map::from_iter([...])` 里的 `count`/`data` 两个键做**深度感知的表达式抽取**（不靠单行正则），按 `(count 表达式, data 表达式)` 归组：

| 命中 | count 表达式 | data 表达式 | 值来源 | 判定 |
|---|---|---|---|---|
| **45** | `Number::from(data.len() as i64)` | `Value::Array(data)` | count = 同一份 data 的长度（计算值，但只依赖 data）；data = `Vec<Value>` | **纯子集，选中** |
| 2 | `Number::from(total)` | `Value::Array(rows.iter().map(v2_appeal_row).collect())` | 服务端 total + 逐行映射 | 混合 |
| 2 | `Number::from(count)` | `Value::Array(data)` | 服务端 count | 混合 |
| 2 | `Number::from(total)` | `Value::Array(data)` | 服务端 total | 混合 |
| 2 | `total.into()` | `Value::Array(data)` | 参数 total | 混合 |
| 1 | `Number::from(names.len() as i64)` | `Value::Array(names)` | 不同变量 | 混合（形状不同） |
| 1 | `Number::from(results.len() as i64)` | `Value::Array(results)` | 不同变量 | 混合 |
| 1 | `Number::from(companies.len() as i64)` | `Value::Array(companies)` | 不同变量 | 混合 |
| 1 | `Number::from(subscribes.len() as i64)` | `Value::Array(subscribes)` | 不同变量 | 混合 |
| 1 | `(count as i64).into()` | `Value::Array(data)` | 参数 count | 混合 |

> 口径说明：t924 的 survey 用单行正则粗计为 52；本轮深度感知抽取后 `count,data` 形态实为 **58 处**（差的是被换行拆开的 `count` 表达式）。上表的 45 是**逐字相同**的那一族。

## 2. 为什么选 express 的 7 处

45 处纯子集里，单文件最集中的是 `express/src/batch_query.rs`（7 处），且这 7 处**逐字相同**（连外层
`Ok(Json(ActionResult::success(Value::Object(…))))` 都一样）。`data` 是 `Vec<Value>`（全部来自
`Value::Array(data)`），没有别的类型混入。

## 3. DTO 形态：非泛型

选的不是 `Page<T>`，而是非泛型 `DataListRow { count: usize, data: Vec<Value> }`：

- 45 处纯子集的 data 都已经是 `Value` 数组（没有任何一处持有 typed row）；
- 泛型 `Page<T>` 会让每个调用点多写一个类型参数，却换不来任何类型安全（`data` 本来就是 `Value`）。

`count` 用 `usize`（原式是 `data.len() as i64`；对真实数据量两者 JSON 同为整数）。

## 4. 收敛

- 新 `express/src/dto/data_list_row.rs`：`DataListRow`（`Serialize`），handler 写字面量
  `DataListRow { count: data.len(), data }`（字段清单工具只把字面量构造计入键，t885 口径）。
- `express/src/lib.rs` 注册 `pub mod dto;`；`batch_query.rs` 引入并使用。
- 7 处 `Ok(Json(ActionResult::success(Value::Object(Map::from_iter([...])))))` →
  `Ok(Json(ActionResult::success(serde_json::to_value(DataListRow { … }).expect(…))))`；响应 JSON 键与值不变。
- 契约测试（`data_list_row.rs` 内）：键恰 `count`/`data`；data 元素形状原样（对象/标量/null）；
  恰好 7 处字面量且无残留手写 count；逐处字面量是 `count: data.len(), data`。

## 5. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把第一处 `count: data.len(),` 注入成 `count: data.len() + 1,`：

```
test dto::data_list_row::dto_contract_tests::data_list_row_literal_derives_count_from_data ... FAILED
assertion `left == right` failed: 第 1 处 DataListRow 字面量必须 count=data.len() 且交 data，实际：count: data.len() + 1, data
```

还原后 `batch_query.rs` SHA256 前后一致：

```
20FD377FD4C4478FAEAADAE6BAC30A440BDA5744F3901919089992AEBF31EB2F
```

## 6. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 31.59s` |
| `cargo test -p express --lib` | 0 | **32 passed / 0 failed / 0 ignored**（无需数据库） |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=59, unparsed=174)` |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 剩余 38 处（未做，待口径）

除 express 的 7 处外，纯子集还散在 17 个文件：`organization_core_entity` 6、`general_core_entity` 4、
`processplatform_core_entity` 4、`file_core_entity` 3、`attendance_core_entity` / `calendar_core_entity` /
`cms_express` / `hotpic_core_entity` / `jpush_core_entity` / `message_core_entity` 各 2、
`attendance` / `attendance_assemble_control` / `correlation_core_entity` / `query_express` 与
`program_center_core_entity` 的五个 handler 各 1。

要一次收完，需要先拍一个口径：**在 shared crate 立一只跨 crate 的 `DataListRow`**（一次收敛 38 处，但扩大
shared 的公开面），还是**各 crate 自建同形 DTO**（与 IdRow 等历史做法一致，但 17 份重复）。本族其余形状
（count=服务端 total / 参数 count / 异名 data）不纯，需逐处分类，不在本单。
