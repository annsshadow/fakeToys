# C3 `id,deleted` 跨 crate 收敛（T939，general + cms）

## 0. 口径（captain 已定）

**各 crate 自建同形 DTO**，不扩大 `shared` 公开面：`IdRow` 等既有 DTO 都是 per-crate
（`cms_assemble_control` 与 `processplatform_assemble_surface` 各有一份），`shared` 保持测试专用。
重复的两字段结构换来 crate 独立演进、无跨 crate 依赖。

- 日期：2026-12-21
- 未 git 操作，未碰 `.local.keys`。

## 1. 取证（本轮两个 crate）

| crate | 处数 | id 来源 | deleted 来源 | 形态 |
|---|---|---|---|---|
| `general_assemble_control` | 6 | 路径参数 `id` | `shared::crud_delete(...)` 的布尔返回值 1 处；受影响行数 `result > 0` 5 处 | 非常量，两种逐字形态 |
| `cms_assemble_control` | 5 | 路径参数 `id` | `shared::crud_delete(...)` 的布尔返回值 | 非常量，单一形态 |

- 复用检查：`file_assemble_control` 已有 `IdDeleted`；`cms_assemble_control` 只有 `DeletedRow { deleted }`
  （单键，**不等价**）；`general_assemble_control` 的 dto 里没有等价结构；`processplatform_assemble_surface`
  的 4 处不在 `lib.rs`（本轮未做，列在 §5）。⇒ 本轮两 crate 各自新建 `IdDeletedRow`。
- 跨 crate 不互相 import（per-crate 口径）。

## 2. 收敛

每个 crate 新增 `src/dto/id_deleted_row.rs`：

```rust
pub struct IdDeletedRow { pub id: String, pub deleted: bool }
```

handler 写字面量 `IdDeletedRow { id, deleted: … }`（字段清单工具只把字面量构造计入键，t885 口径），
替换掉 `Value::Object(Map::from_iter([...]))`：

- `cms_assemble_control`：5 处，均为 `deleted: deleted`；
- `general_assemble_control`：6 处，`deleted: deleted` × 1、`deleted: result > 0` × 5。

响应 JSON 逐键不变（`{"id": <id>, "deleted": <bool>}`）。

## 3. 契约（每 crate 4 支）

- 键恰好 `id`/`deleted` 且 `deleted` 是布尔（`serde_json::Map` 默认 BTreeMap ⇒ 字母序 `deleted,id`）；
- `false` 仍是布尔 false；
- 字面量总数恰等于该 crate 处数（cms 5 / general 6）；
- 逐处字面量形态：cms 全是 `id, deleted: deleted`；general 是 `id, deleted: deleted` 与
  `id, deleted: result > 0` 两种，且数量恰为 (1, 5)。

> cms 的契约刻意**不**断言「全文件无 `("deleted".to_string(), Value::Bool(`」：同 crate 的
> `DeletedRow` 回执本来就是那个形状，用全文件残留判据会误伤。

## 4. 注入反证（每 crate 一次：`deleted` 前插 `!` → 精确红 → 还原 SHA256 一致）

| crate | 红读数 | SHA256（注入前 = 还原后） |
|---|---|---|
| `cms_assemble_control` | `assertion `left == right` failed: 第 1 处 IdDeletedRow 字面量必须回传 id 与 crud_delete 的返回值，实际：id, deleted: !deleted` | `D2F38C172F5672C44B4E34129F1D4AE55670DF733D5942F5B2CFA21C34828A14` |
| `general_assemble_control` | `第 1 处 IdDeletedRow 字面量形状不认识：id, deleted: !deleted` | `BA42DBF47842501B797EED8B2D04758E3D118E66D8480C9BABBCA6265B917A18` |

两次都是二进制往返，`equal=True`。

## 5. 目标 crate test（带库说明）与剩余清单

| crate | 结果 | 库说明 |
|---|---|---|
| `cms_assemble_control` | **436 passed / 0 failed / 4 ignored** | 无需库 |
| `general_assemble_control` | 77 passed / **2 failed** / 35 ignored | 两条失败 `r7_securityclearance_enable_persists_session_creator`、`b2_qrcode_create_persists_session_creator`：`db: Backend(Error { kind: Connect … ConnectionRefused(10061) })` ⇒ 本机无 PostgreSQL |

`id,deleted` 剩余（`Map`/`json!` 键集恰为 id+deleted 的现量）：`processplatform_assemble_surface` 4、
`hotpic_assemble_control` 3、`processplatform_service_processing` 3、`attendance_assemble_control` 2、
`attendance_core_entity` 2、`search` 2，以及 cms/general 各 1 处异形残留与 file/component/jpush/message/
personal_extend/program_center/correlation_service_processing 各 1。**每处仍需先核对值来源**才可收敛。

## 6. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 34.69s` |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)`，无漂移 |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 边界

- 只改本轮两族：`cms_assemble_control` 与 `general_assemble_control` 的 dto/mod/lib，外加本 note。
- 未动 `file_assemble_control` 的 `IdDeleted`（不同 crate，per-crate 口径）。
