# C3 `count,data` 分批收敛（批次 2，T931）

## 0. 口径（沿用 t929，captain 已定）

**各 crate 自建同形 DTO**，不扩大 `shared` 公开面（理由：IdRow 等既有 per-crate 先例、shared 保持测试专用、
crate 独立演进无跨 crate 依赖）。

- 日期：2026-12-21
- 未 git 操作，未碰 `.local.keys`。

## 1. 批次 2（8 个 crate，13 处）

| crate | 纯子集处数 | DTO 落点 | 注册 |
|---|---|---|---|
| `attendance_core_entity` | 2 | `src/dto/data_list_row.rs` | 新建 `dto/mod.rs` + `lib.rs` `pub mod dto;` + import |
| `calendar_core_entity` | **1** | 同上 | 同上 |
| `cms_express` | 2 | 同上 | 同上 |
| `hotpic_core_entity` | 2 | 同上 | 同上 |
| `jpush_core_entity` | 2 | 同上 | 同上 |
| `message_core_entity` | 2 | 同上 | 同上 |
| `attendance` | 1 | 同上 | 同上 |
| `correlation_core_entity` | 1 | 同上 | 同上 |

统一替换为字面量

```rust
serde_json::to_value(DataListRow { count: data.len(), data }).expect("DataListRow 必须可序列化")
```

## 2. 对派单清单的两处订正（如实记）

- `attendance_assemble_control` 唯一候选并不是纯子集：它是**三键** `{exportFlag, count, data}`
  （`lib.rs:7972`）。我按流程先建了 DTO，发现不匹配后**整 crate 回退到 HEAD 字节**
  （`lib.rs` 与 `dto/mod.rs` 都用 `git show HEAD:` 的 blob 写回，`git status` 已干净）。
- `calendar_core_entity` 两处里只有一处在 `{count,data}` 纯子集；另一处是
  `{count, calendarId, data}`（`lib.rs:862`），刻意保留手写。对应 DTO 的契约因此只钉 1 处，
  并在测试里写明「同文件另有一处三键回执，故意保留」。

因此派单里的「21 处」是按 count 表达式粗计的；真正纯子集在批次 2 里是 **13 处**。

## 3. 契约测试（每 crate 4 支）

键恰 `count`/`data`（字母序）；`data` 元素形状原样；本 crate 字面量数 = 处数；逐处归一化等于
`count: data.len(), data`。八只子集：`cargo test -p <8 crates> --lib data_list_row` → **每 crate 4 passed**。

## 4. 注入反证（每 crate 一次：count+1 → 精确红 → 还原 SHA256 一致）

统一注入第一处 `count: data.len(),` → `count: data.len() + 1,`，红读数逐字：

```
assertion `left == right` failed: 第 1 处 DataListRow 字面量必须 count=data.len() 且交 data，实际：count: data.len() + 1, data
```

| crate | 注入前 = 还原后 SHA256 |
|---|---|
| `attendance_core_entity` | `EF02D4A5232E70C1D69E98EEA7A1C5F8DD94668B838C5BAC93908114B6301E6B` |
| `calendar_core_entity` | `74FE24DB9830D3B493A546BEB1DD682F7F7F7C4D22480CABABE24AA0C9C3ED66` |
| `cms_express` | `62D0F7C4A445738BFFDC8DF036CE6DF6E9ADA75F3FAF7B81F7AAF997047A9399` |
| `hotpic_core_entity` | `F13917BEAC8EFB5A0E98A7C984D7EC097CF05F245748122FED0E058AB20FB4CF` |
| `jpush_core_entity` | `CD38F2EDCB5A3E710F45750162513EFAD613F654E2301FF4AB5CFAD0825880A9` |
| `message_core_entity` | `1E40FA06528CB68DDC0899775646C202CAD30702C6501F64AA143FA325B327EF` |
| `attendance` | `DF98AEA0F463300552669E92EDAA6031F6A9E3D301D2509A50A0552FEBC3F8E4` |
| `correlation_core_entity` | `8565DE32EE850258641550474A0AE51E18AC4A9D6F4FE62E3C80987DA1602744` |

（八次均为二进制往返，`equal=True`。）

## 5. 目标 crate test（带库说明）

| crate | 结果 | 说明 |
|---|---|---|
| `attendance` | 12 passed / 0 failed | 无需库 |
| `attendance_core_entity` | 25 passed / 1 failed | `security_gate_tests_b82`：无 PostgreSQL |
| `calendar_core_entity` | 20 passed / 2 failed | `security_gate_tests_b70` ×2：无 PG |
| `cms_express` | 11 passed / 0 failed | 无需库 |
| `hotpic_core_entity` | 16 passed / 1 failed | `security_gate_tests_b72`：无 PG |
| `jpush_core_entity` | 22 passed / 2 failed | `security_gate_tests_b72` ×2：无 PG |
| `message_core_entity` | 18 passed / 1 failed | 无 PG |
| `correlation_core_entity` | 16 passed / 0 failed | 无需库 |

所有失败都是 `test sea_orm db: "Connection Error: pool timed out while waiting for an open connection"`。

## 6. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 35.62s` |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `python scripts/field_inventory_snapshot.py --check` | **1（漂移，已归因）** | `DRIFT work_u2_v3_retract: unused_columns -[id, xid]`。该 handler 在 `processplatform_assemble_surface/src/work.rs`（当前工作树 `M`，由并行成员在改），**不在本单触碰的 8 个 crate 里**；快照由 captain/该成员按现量更新即可。unused_columns 59 → 57。 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 剩余（批次 3，6 处 / 6 文件）

- `query_express/src/lib.rs` 1
- `program_center_core_entity/src/handlers/{agent,application,invoke,script,structure}.rs` 各 1（共 5）

两族都是逐字相同的 `{count: data.len(), data}`，按同口径各建一只 `DataListRow` 即可。
