# jpush 列表接口的 name 字段：显式约定 + 行为测试（T937）

- 日期：2026-12-21
- 范围：`oa4rust/backend/crates/jpush_assemble_control/src/lib.rs`（只改这一份产品文件）
- 未 git 操作，未碰 `.local.keys`。

## 1. 取证

`list_control_apps`（`lib.rs` 内）：

```sql
SELECT target as id, COUNT(*) as cnt FROM x_jpush WHERE deleted_at IS NULL GROUP BY target ORDER BY target ASC
```

映射（改前）：

```rust
("id".to_string(),   Value::String(row.get::<_, Option<String>>("id").unwrap_or_default())),
("name".to_string(), Value::String(row.get::<_, Option<String>>("id").unwrap_or_default())),  // ← 读 id
("enabled".to_string(), Value::Bool(row.get::<_, i64>("cnt") > 0)),
```

- SQL 只投影两列：`target as id` 与 `cnt`。**没有 name 列可读**。
- 本 crate 对 `x_jpush` 的全部列引用：`id, title, content, target, creator, create_time, deleted_at`
  （`lib.rs` 的其它 handler：:158/:193/:224/:242/:281/:310/:348/:385/:432）。
  `name` 只出现在 `x_jpush_template`（`migrations/029_create_missing_core_entity_tables.sql:189-194`），
  那是另一张表，不是本控制台列表的数据源。
- 同 crate 的另一条列表接口（推送清单 `:193`）投影的是 `title/content/target/creator/create_time`，
  没有 name。
- 前端：`JPushApp` 把 `/jpush_assemble_control/list/control/apps` 列为**未被消费的只读列表**
  （R603 之前的调查里就是这一档），没有页面依赖 `name` 的语义。

**判定**：不是复制粘贴错误，而是「该表根本没有名称列」。按任务第 2 条的第二种处置：
写成**显式约定**并用测试钉住 `name == id == target`，不改 SQL。

## 2. 修法（最小）

把行映射抽成纯函数并写清约定：

```rust
/// x_jpush 没有名称列：这一行是按 target 分组的聚合，id 与 name 都回显 target 是
/// 显式约定（不是复制粘贴错误，t937）；enabled 表示该 target 下还有未删除的推送。
fn control_app_entry(target: Option<String>, cnt: i64) -> Value
```

handler 改为 `row.get("id")` / `row.get("cnt")` 调它；响应 JSON 逐键不变。

## 3. 测试（先红后绿）

新增 `control_app_tests` 三支：

- `name_echoes_target_by_convention`：`Some("all"), 3` ⇒ `{"id":"all","name":"all","enabled":true}`；
- `missing_target_is_empty_and_disabled`：`None, 0` ⇒ `{"id":"","name":"","enabled":false}`；
- `exactly_three_keys`：恰好 `enabled/id/name` 三键。

## 4. 注入反证（改坏行为 → 精确红 → 还原 SHA 一致）

把 `("name", Value::String(target))` 注入成 `Value::String("wrong")`：

```
× control_app_tests::name_echoes_target_by_convention
× control_app_tests::missing_target_is_empty_and_disabled
assertion `left == right` failed
  left: Object {"enabled": Bool(true), "id": String("all"), "name": String("wrong")}
 right: Object {"enabled": Bool(true), "id": String("all"), "name": String("all")}
```

还原后 `lib.rs` SHA256 前后一致：
`6FB256106CE381CF1081C02F2363E51C8D480ECFEBBBE3BF533C6FDD74BFD9B3`。

## 5. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 25.06s` |
| `cargo test --no-fail-fast -p jpush_assemble_control --lib` | 0 | **40 passed / 0 failed / 1 ignored**（这个 crate 的 lib 测试不需要数据库） |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)` —— 无漂移 |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 边界

- 没有改 SQL（表无 name 列，改 SQL 只能 SELECT 不存在的列或别名回 id，等价）。
- 没有动前端（该端点无消费者）。
