# C3 `count,data` 批次 3：最后 6 处（T933）

## 0. 口径（沿用 t929/t931，captain 已定）

**各 crate 自建同形 DTO**，不扩大 `shared` 公开面。未 git 操作，未碰 `.local.keys`。

## 1. 批次 3（2 个 crate，6 处）

| crate / 文件 | 处数 | DTO 落点 | 注册 |
|---|---|---|---|
| `query_express/src/lib.rs` | 1 | `src/dto/data_list_row.rs` | 新建 `dto/mod.rs` + `lib.rs` `pub mod dto;` + import |
| `program_center_core_entity/src/handlers/{agent,application,invoke,script,structure}.rs` | 5（各 1） | `src/dto/data_list_row.rs` | `dto/mod.rs` 追加 + 五个 handler 文件各自 import |

统一替换为

```rust
serde_json::to_value(DataListRow { count: data.len(), data }).expect("DataListRow 必须可序列化")
```

## 2. 已清零

最终普查（全仓非测试源码，键集**恰好** `count,data` 且 count 为 `data.len()` 的 `Map::from_iter`）：

```
remaining pure count,data sites: 0
```

`count,data` 纯子集自本轮起**已清零**（含 t928 的 express 7、t929 的 17、t931 的 13、本轮的 6）。

**刻意保留的非纯子集**（形状不同，不属于本族）：

- `{exportFlag, count, data}`：`attendance_assemble_control/src/lib.rs:7972`；
- `{count, calendarId, data}`：`calendar_core_entity/src/lib.rs:862`；
- 其它混合形态（t928 survey 表）：count = 服务端 total、count = 参数、count = `total.into()`、data 来自
  `rows.iter().map(...)` 逐行映射等。

## 3. 契约测试（每 crate 4 支）

键恰 `count`/`data`（字母序）；`data` 元素形状原样；字面量数（query_express 1；program_center 五个文件合计 5、每个恰 1）；逐处归一化等于
`count: data.len(), data`。两只子集均 **4 passed**。

## 4. 注入反证（每 crate 一次：count+1 → 精确红 → 还原 SHA256 一致）

| crate / 注入文件 | 红读数 | SHA256（注入前 = 还原后） |
|---|---|---|
| `query_express/src/lib.rs` | `assertion `left == right` failed: 第 1 处 DataListRow 字面量必须 count=data.len() 且交 data，实际：count: data.len() + 1, data` | `28D45F2D720B529B026BD699F054DF9A73D54147FEB962100BCD2878E70B8A0E` |
| `program_center_core_entity/src/handlers/agent.rs` | `assertion `left == right` failed: agent: 字面量必须 count=data.len() 且交 data，实际：count: data.len() + 1, data` | `A2C6D7518E8A60CF93814589787909C86B9AEBE4CD813E760401B4230449817A` |

两次都是二进制往返，`equal=True`。

## 5. 目标 crate test（带库说明）

| crate | 结果 | 说明 |
|---|---|---|
| `program_center_core_entity` | **54 passed / 0 failed** | 无需库 |
| `query_express` | 15 passed / 1 failed | `security_gate_tests_b84::b84_writes_reject_without_session`：无 PostgreSQL |

## 6. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 53.35s` |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `python scripts/field_inventory_snapshot.py --check` | **1（外部漂移）** | `DRIFT work_u2_v3_retract: unused_columns -[id, xid]`。该 handler 在 `processplatform_assemble_surface/src/work.rs`（工作树 `M`，并行成员在改），**不在本单两个 crate 里**；按任务要求只归因、不改快照。 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 边界

- 只改本族：`query_express` 与 `program_center_core_entity` 的 DTO/注册/import/6 处 handler；外加本 note。
- 未碰 `.local.keys`，未 git add/commit/push。
