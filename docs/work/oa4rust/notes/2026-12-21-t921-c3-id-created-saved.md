# C3 收敛：cms 的 `["id","created"]` / `["id","saved"]` 各 5 处（T921）

- 日期：2026-12-21
- 范围：`oa4rust/backend/crates/cms_assemble_control`（`src/lib.rs`、`src/dto/{mod.rs,id_created.rs,id_saved.rs}`）
- 性质：C3 行映射收敛（响应 JSON 逐键不变）。未 git 操作，未碰 `.local.keys`。

## 1. 取证

| 族 | 原写法（10 处） | 键集 | 值来源 |
|---|---|---|---|
| 创建回执 | `serde_json::Map::from_iter([("id", Value::String(id)), ("created", Value::Bool(true))])` | `id`、`created` | `id` 是 `shared::crud_create` 返回的**服务端生成 id**；`created` 是**常量 `true`** |
| 保存回执 | 同形，键 `id`、`saved` | `id`、`saved` | `id` 是**路径参数**（`axum::extract::Path<String>`）；`saved` 是 `shared::crud_save` 的**布尔返回值**（是否命中行），**不是常量** |

两族值语义不同（常量 vs 变量），所以**不合并**成一个通用的 `IdFlag { id, flag: bool }`：
`created` 恒真、`saved` 可为假（未命中行仍是合法结果），分开的 `from_*`/字段名才说得清。
两族都没有查询行，因此都不提供 `from_row`（参考的 `id_row.rs` 是行映射，这两族不是）。

## 2. 工作树继承与复核

attempt 1–3 已在工作树落下：新增 `dto/id_created.rs`、`dto/id_saved.rs`，`dto/mod.rs` 注册，`lib.rs` 的 10 处替换为
`serde_json::to_value(IdCreated { id, created: true })` / `IdSaved { id, saved }`（`git diff --stat`：lib.rs +44/−60）。
本轮复核现量：`IdCreated {` 5 次、`IdSaved {` 5 次，无残留手写 `created`/`saved` 映射。

**本轮修掉其中一片**：`id_created_serializes_exactly_two_keys` 原断言键序为声明序 `["id","created"]`，
而 `serde_json::Map` 默认是 `BTreeMap`（字母序）⇒ 实测 `left: ["created","id"]`。已按现量改为
`["created","id"]` 并注明原因（`id_saved` 因 `id < saved` 恰好不受影响）。

## 3. DTO 与契约测试

- `IdCreated { id: String, created: bool }`、`IdSaved { id: String, saved: bool }`，均 `Serialize`。
  handler 里刻意保留**字面量构造**（字段清单工具只把字面量构造计入键，t885 口径）。
- 契约测试（各自 `dto_contract_tests`）：
  - 键恰两个、值类型正确（布尔不是数字/字符串）、`false` 仍是布尔；
  - 每个目标 handler **恰 1 次**字面量构造、无残留手写映射、总数恰 5；
  - 逐处字面量回传的值：`created: true` 常量 / `saved` 变量。

## 4. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `lib.rs` 第一处 `IdCreated { id, created: true }` 注入成 `created: false`：

```
running 4 tests
test dto::id_created::dto_contract_tests::id_created_literal_reports_true ... FAILED
assertion `left == right` failed: 第 1 处 IdCreated 字面量必须回传 id 且 created: true，实际：id, created: false
test result: FAILED. 3 passed; 1 failed
```

还原后 `lib.rs` SHA256 前后一致：

```
2E6EA83230E617C6F534F397B2B22B3391DA110D4CF66837A4D9CE4B34A98E4D
```

## 5. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | 先 `cargo fmt -p cms_assemble_control` 收了我的 DTO 文件（未动别的 crate） |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 40.44s` |
| `cargo test -p cms_assemble_control`（lib） | 0 | **432 passed / 0 failed / 4 ignored** |
| `cargo test -p cms_assemble_control`（集成 `appdict_path_levels`） | 1 | `admin 连接: Backend(Error { kind: Connect … code: 10061, ConnectionRefused })` ⇒ **本机没有 PostgreSQL**，环境限制而非代码缺陷 |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `field-inventory: OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=65, unparsed=174)` |
| `python scripts/check_openapi_up_to_date.py` | 0 | `openapi-paths: 生成物与路由源码一致（2 个文件）` |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | `OK: 66 个产物与生成器逐字一致（1871 条 tokio 测试）` |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | `生成物与生成器一致（2 组）` |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 边界

- 只改 cms 这一族：两个 DTO 文件、`dto/mod.rs`、`lib.rs` 的 10 处；未动其它 crate。
- 响应 JSON 逐键不变：`IdCreated` 序列化为 `{"id","created"}`、`IdSaved` 为 `{"id","saved"}`，与手写映射同键同类型。
