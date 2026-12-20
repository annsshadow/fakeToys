# C3 `saved/created` 跨 crate 分批收敛（T948）

## 0. 口径

per-crate 自建同形 DTO，不跨 crate 引用、不扩大 `shared`。未 git 操作，未碰 `.local.keys`。

## 1. 取证（逐处值来源）

| crate / 位置 | 键集 | id 来源 | saved/created 来源 |
|---|---|---|---|
| `file_assemble_control/src/lib.rs:1319` | id,saved | 路径参数 | 常量 `true` |
| `file_assemble_control/src/lib.rs:4389` | id,saved | 路径参数 | 常量 `true` |
| `personal_extend/src/personal.rs:271` | id,saved | 局部 `final_id` | 常量 `true` |
| `personal_extend/src/personal.rs:407` | id,created | 路径参数 | 常量 `true` |
| `personal_extend/src/personal.rs:437` | id,saved | 路径参数 | 布尔 `saved`（crud 结果） |
| `general_assemble_control/src/lib.rs:260` | id,created | 路径参数 | 常量 `true` |
| `general_assemble_control/src/lib.rs:278` | id,saved | 路径参数 | 布尔 `saved` |
| `search/src/lib.rs:966` | id,created | 路径参数 | 常量 `true` |
| `search/src/lib.rs:990` | id,saved | 路径参数 | 布尔 `saved` |
| `attendance_assemble_control/src/lib.rs:4652/8186` | id,created | 路径参数 | 常量 `true`（**本批未做，列剩余**） |

- `saved` / `created` 全部是**布尔**，没有时间戳等异形（不需要保留例外）。
- 没有查询行来源，因此 DTO 不提供 `from_row`；`id` 由 handler 现成值传入。

## 2. 收敛

四个 crate 各新增 `src/dto/write_receipt.rs`（`personal_extend` 此前没有 dto 模块，本轮新建并在 `lib.rs` 注册 `pub mod dto;`）：

| crate | DTO | 字面量形态（契约白名单，逐字） |
|---|---|---|
| `file_assemble_control` | `IdSavedRow` | `id, saved: true` ×2 |
| `personal_extend` | `IdSavedRow` / `IdCreatedRow` | `id: final_id, saved: true`、`id: id, saved: saved` / `id: id, created: true` |
| `general_assemble_control` | `IdSavedRow` / `IdCreatedRow` | `id: id, saved: saved` / `id: id, created: true` |
| `search` | `IdSavedRow` / `IdCreatedRow` | 同 general |

handler 由 `Map::from_iter([...])` 改为 `serde_json::to_value(Dto { … }).expect(…)`；响应 JSON 逐键不变。

## 3. 契约（4 支，每 crate）

键恰 `id`/`saved` 或 `id`/`created` 且为布尔；`false` 仍是布尔；每只 DTO 的字面量数等于取证数；
逐处字面量形态必须落在上表白名单里（**逐字白名单，不是任意值**）。

## 4. 注入反证（每 crate 一次 → 精确红 → 还原 SHA256 一致）

统一把第一处字面量的布尔值翻成 `false`：

| crate | 红读数 | SHA256（注入前 = 还原后） |
|---|---|---|
| `file_assemble_control` | `assertion left == right failed: 第 1 处 IdSavedRow 字面量必须回传 id 且 saved: true，实际：id, saved: false` | `7210EAB53E2AEB9C097D0F7607B0DDCA27957660E0CBC0B67DC2E2E238B5430C` |
| `personal_extend` | `assertion left == right failed: IdSavedRow 字面量形态与取证不符` | `37D72C4C70383836BA5A609064A10452C3B0F6EEED22433B617445A43178FC50` |
| `general_assemble_control` | `assertion left == right failed: IdCreatedRow 字面量形态与取证不符` | `C7C3D2481FCFA8383AA4B842D1AD01BA9F69DEB32C08A0B1272D84B90173489E` |
| `search` | `assertion left == right failed: IdCreatedRow 字面量形态与取证不符` | `C1C0AD5A3B2C17666C36DAC27B7E55E63BB0374834B91A3D6264037C2E5A6F12` |

## 5. 目标 crate test（带库说明）

| crate | 结果 | 说明 |
|---|---|---|
| `file_assemble_control` | 132 passed / **1 failed** / 29 ignored | `b3_non_admin_can_delete_own_file_entity`：无 PostgreSQL |
| `general_assemble_control` | 81 passed / **2 failed** / 35 ignored | `b2_qrcode_create…`、`r7_securityclearance…`：无 PostgreSQL |
| `personal_extend` | **24 passed / 0 failed** / 1 ignored | 无需库 |
| `search` | **26 passed / 0 failed** | 无需库 |

## 6. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 39.29s` |
| 四份 snapshot --check | 0 | field_inventory OK 无漂移；openapi 2 文件；generated tests 66/1871；generated artifacts 2 组 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 7. 剩余

- `attendance_assemble_control` 的 2 处 `{id, created: true}`（本批未做）。
- t944 resurvey 的其它族（`id,name`、`enabled,id,name` 等）见 `2026-12-21-t944-c3-resurvey.md`。
