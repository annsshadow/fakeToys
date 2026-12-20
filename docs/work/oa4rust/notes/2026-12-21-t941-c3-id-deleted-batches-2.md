# C3 `id,deleted` 收敛续（T941，hotpic + processplatform_service_processing）

## 0. 口径（captain 已定）

**各 crate 自建同形 DTO**，不扩大 `shared` 公开面（`shared` 保持测试专用；重复的两字段结构换来
crate 独立演进）。未 git 操作，未碰 `.local.keys`。

## 1. 本轮取证与收敛

| crate | 处数 | id 来源 | deleted 来源 | 契约 | 注入反证 |
|---|---|---|---|---|---|
| `hotpic_assemble_control` | 3 | 路径参数 | `result > 0` ×2、常量 `false` ×1 | 4 passed | 红：`形状不认识：id, deleted: result > 1`；SHA `9BAEC9EF…E54E5` 前后一致 |
| `processplatform_service_processing`（`u2.rs`） | 3 | handler 局部 | 常量 `true` ×1、`n > 0` ×2 | 4 passed | 红：`形状不认识：id, deleted: false`；SHA `22270872…19222C` 前后一致 |

每个 crate 新增 `src/dto/id_deleted_row.rs`：

```rust
pub struct IdDeletedRow { pub id: String, pub deleted: bool }
```

`dto/mod.rs` 注册、源文件 import，并把 `Value::Object(Map::from_iter([...]))` / `json!({...})`
替换为 `serde_json::to_value(IdDeletedRow { id, deleted: … }).expect(…)`；响应 JSON 逐键不变。

## 2. processplatform_assemble_surface（4 处已收敛，但本机无法执行契约）

- 取证：`attachment.rs:181/:1236` 常量 `true`；`attachment.rs:287` 与 `snap.rs:50` 是 `n > 0`。
- 已新建 `dto/id_deleted_row.rs`（契约 `include_str!` 两份源文件，形态 true×2 / n>0×2）并替换 4 处；
  `cargo check -p processplatform_assemble_surface --all-targets` → 0。
- **但测试二进制在本机链接不过**：`printpdf v0.13.1` 是该 crate 的直接依赖，
  `x86_64-w64-mingw32-gcc` 链接时 `collect2.exe: error: ld returned 1 exit status`（既有环境问题，与本改动无关）。
  ⇒ 本机没有 GREEN、也没有注入臂；契约会在能链接 printpdf 的 CI 上执行。静态核对：4 处字面量、
  形态 true×2 / n>0×2。

## 3. 目标 crate test（带库说明）

| crate | 结果 | 说明 |
|---|---|---|
| `hotpic_assemble_control` | **43 passed / 0 failed** | 无需库 |
| `processplatform_service_processing` | 277 passed / **8 failed** / 27 ignored | 8 条全为 `t210_null_row_tests`：无 PostgreSQL（ConnectionRefused） |
| `processplatform_assemble_surface` | **无法执行** | printpdf 链接失败（§2） |

## 4. 剩余 `id,deleted`（Map/json! 键集恰为 id+deleted 的现量）

`attendance_assemble_control` 2、`attendance_core_entity` 2、`processplatform_service_processing` 2、
`search` 2；`cms_assemble_control`、`cms_core_entity`（DTO 定义）、`component_assemble_control`、
`correlation_service_processing`、`file_assemble_control`、`general_assemble_control`、
`hotpic_assemble_control`、`jpush_assemble_control`、`message_assemble_communicate`、
`personal_extend`、`processplatform_assemble_surface`、`program_center_core_entity` 各 1。
每处仍需先核对值来源（常量 / crud_delete / rows>0 / 行字段）再收敛。

## 5. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 33.72s` |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)`，无漂移 |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 边界

- 只改本族：`hotpic_assemble_control`、`processplatform_service_processing`、
  `processplatform_assemble_surface` 的 DTO/注册/import/替换，外加本 note。
