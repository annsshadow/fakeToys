# C3 `count,data` 剩余 38 处：按 crate 分批收敛（T929，批 1）

## 0. 口径（captain 已定）

**各 crate 自建同形 DTO**，不扩大 `shared` 的公开面。理由：`IdRow` 等既有 DTO 都是 per-crate
（`cms_assemble_control` 与 `processplatform_assemble_surface` 各有一份）；`shared` 目前只放
`mock_client` / `testing`，保持测试专用。重复的两字段结构换来 crate 独立演进、无跨 crate 依赖。

- 日期：2026-12-21
- 前置：t928（`express` 7 处已收敛，本单不动它）。
- 未 git 操作，未碰 `.local.keys`。

## 1. 批次 1（本单完成 4 个 crate，共 17 处）

| crate | 处数 | DTO 落点 | 注册 |
|---|---|---|---|
| `file_core_entity` | 3 | `src/dto/data_list_row.rs` | `dto/mod.rs` + `lib.rs` import |
| `general_core_entity` | 4 | `src/dto/data_list_row.rs` | 同上 |
| `processplatform_core_entity` | 4 | `src/dto/data_list_row.rs` | **新建** `dto/mod.rs`，`lib.rs` 加 `pub mod dto;` + import |
| `organization_core_entity` | 6 | `src/dto/data_list_row.rs` | `dto/mod.rs` + `lib.rs` import |

每处替换前都先确认：`data` 已是 `Value` 数组（`Value::Array(data)`）、`count = data.len()`
（`Number::from(data.len() as i64)`）。替换后统一为字面量

```rust
serde_json::to_value(DataListRow { count: data.len(), data }).expect("DataListRow 必须可序列化")
```

外层 `Ok(Json(ActionResult::success(…)))` / `Ok(Value::Object(…))` 形状不变，响应 JSON 逐键不变。

## 2. 契约测试（每个 crate 的 `data_list_row.rs` 内）

- 键恰好 `count`、`data`（`serde_json::Map` 默认 BTreeMap ⇒ 字母序）；
- `data` 元素形状原样保留（对象/标量/null）；
- 本 crate `lib.rs` 里 `DataListRow {` 字面量数恰等于该 crate 的处数（3/4/4/6），且无残留
  `Number::from(data.len() as i64)`；
- 逐处字面量归一化后等于 `count: data.len(), data`。

## 3. 注入反证（每 crate 一次：count+1 → 精确红 → 还原 SHA256 一致）

统一注入第一处 `count: data.len(),` → `count: data.len() + 1,`，红读数逐字：

```
assertion `left == right` failed: 第 1 处 DataListRow 字面量必须 count=data.len() 且交 data，实际：count: data.len() + 1, data
test result: FAILED. 3 passed; 1 failed; …
```

| crate | 注入前 SHA256 | 还原后 SHA256 | 一致 |
|---|---|---|---|
| `file_core_entity` | `BC1BE28AD6AB1C871F63BDE71A1E9538309EDC10C4E4646DBAAB84E0E16EA02E` | 同左 | ✅ |
| `general_core_entity` | `FBCC20CFD640C4CD644A7C90B90ABE32288E37A1AB5BC72A8AB80E9F0A0D6972` | 同左 | ✅ |
| `processplatform_core_entity` | `D9B006F686886AEA09757278CDE1E911A4315FEF5F11C7DA923092D930F9B8A2` | 同左 | ✅ |
| `organization_core_entity` | `7DA08F12A17B2DB18E631661344DE044ED1DCC30B0E3FAADD4527854B6DE6682` | 同左 | ✅ |

> 过程如实记：第一次对 `file_core_entity` 做注入/还原时用 Python 文本模式读写，行尾被规范化，SHA 对不上；
> 之后全部改用**二进制读写**的注入脚本，上表读数都是二进制往返的结果。

## 4. 连带修改（契约随收敛更新）

`general_core_entity` / `organization_core_entity` 的 `dto/row_dto.rs` 契约二原本**允许** list 类 handler
残留 1 处 `Map::from_iter`（即 count/data 包装）。本轮把该包装收敛后，判据改为**一律 0**，
并删掉「残留 Map 必须是 count/data」的分支（不再有残留）。这是判据随事实收紧，不是放松。

## 5. 目标 crate test（带库说明）

| crate | 结果 | 库说明 |
|---|---|---|
| `file_core_entity` | 44 passed / 1 failed / 0 ignored | 失败 `security_gate_tests_b78::b78_writes_reject_without_session`：本机无 PostgreSQL |
| `general_core_entity` | 43 passed / 1 failed | 失败 `security_gate_tests_b65::…`：`need a reachable PostgreSQL` |
| `processplatform_core_entity` | **19 passed / 0 failed** | 无需数据库 |
| `organization_core_entity` | 59 passed / 1 failed | 失败 `security_gate_tests_b80::…`：`pool timed out`（无 PG） |

四只 DTO 子集各自 `4 passed`。

## 6. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 46.40s` |
| 四份 snapshot --check | 0 | field_inventory `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=59, unparsed=174)`（与 t928 同计数，**无漂移**）；openapi 2 文件一致；generated tests 66 产物/1871；generated artifacts 2 组 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 后续批次（剩余 21 处 / 13 个文件）

`attendance_core_entity` 2、`calendar_core_entity` 2、`cms_express` 2、`hotpic_core_entity` 2、
`jpush_core_entity` 2、`message_core_entity` 2、`attendance` 1、`attendance_assemble_control` 1、
`correlation_core_entity` 1、`program_center_core_entity` 5（五个 handler 各 1）、`query_express` 1。

按同样口径各建一只 `DataListRow` 即可（共 13 份重复结构，captain 已接受）。
