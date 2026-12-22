# DTO 收敛：organization 的 x_org_person 5 键人员卡行（OrgPersonBriefRow）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t573（DTO 收敛下一族，门槛同 t565）
- crate：`oa4rust/backend/crates/organization_assemble_control`
- 新增：`src/dto/org_person_brief_row.rs`（`OrgPersonBriefRow` + 5 条契约测试）
- 修改：`src/dto/mod.rs`、`src/lib.rs`（2 处）、`src/u2_org.rs`（1 处）

## 1. 选型与门槛

候选族：`x_org_person` 的 `{id,name,mobile,email,unitId}` 5 键，恰好 3 处：

| handler | 文件 |
|---|---|
| `personcard_listVCf_idList` | `lib.rs` |
| `personcard_listPersonalVCf_idList` | `lib.rs` |
| `users_list` | `u2_org.rs` |

门槛逐项：

- **≥3 处**：恰好 3 处 ✓
- **映射一致**：三处键集与读法一致 ✓（注意：两处是 `row.get("id")` 推断 `String`，
  一处是显式 `row.get::<_, String>("id")`，**运行时完全等价**；不是 Option vs 裸读那种语义差异）
- **SELECT 列全消费**：三处都是 `SELECT id, name, mobile, email, unit_id FROM x_org_person ...`，
  5 列全部被消费 ✓
- **同族 NULL 读法一致**：`id`/`name` 非 Option（NULL panic），`mobile`/`email`/`unit_id`
  为 `Option<String>` + `unwrap_or_default()`（NULL → `""`）✓
- **无计算值 / 无入参回显** ✓

被排除的候选（逐条理由）：

| 候选 | 理由 |
|---|---|
| organization `permissionsetting` 5 键 ×3 | `_mockdeletetoget` 的 `name/unit_id/creator` 裸读、另两处 `Option` → **同族 NULL 不一致**，按要求继续排除（统一会改行为） |
| organization `unit` 6 键 ×4 | `level/sort` 在不同 handler 里分别是字符串与数字 → 形状不稳定 |
| organization `group` 6 键 ×6 | 已收敛（GroupRow），剩余是有意保留的 NULL 例外 |
| `{value}` / `{id,updated}` / `{count,data}` / `{id}` 包装族 | 单键包装、入参回显、计算值 → 非行映射 |

## 2. 改动

新 DTO（`#[serde(rename_all = "camelCase")]`）：

```rust
pub struct OrgPersonBriefRow {
    pub id: String, pub name: String, pub mobile: String,
    pub email: String, pub unit_id: String,
}
```

`from_row`：`id`/`name` 显式 `row.get::<_, String>(..)`（统一两处推断与一处显式写法，语义不变），
其余三列 `Option<String>` + `unwrap_or_default()`。

三处映射改为 `serde_json::to_value(OrgPersonBriefRow::from_row(row)).expect(...)`；
`lib.rs` 与 `u2_org.rs` 各加 `use crate::dto::org_person_brief_row::OrgPersonBriefRow;`。

## 3. 命名上的一个真实教训

第一版 DTO 叫 `OrgPersonCardRow`。同 crate 已有 `PersonCardRow` 的契约守卫，它用
`LIB_SRC.matches("PersonCardRow::from_row(").count() == 10` 计数 —— `OrgPersonCardRow::from_row(`
**包含**这个子串，于是计数变成 12，别人的守卫误红：

```
assertion `left == right` failed: 只有 10 个标准函数可套用 PersonCardRow，异常函数必须保持手写
```

处理方式：**改我自己的名字**（`OrgPersonBriefRow`），而不是去改别人的判据。
之后 `dto_contract_person*` 共 13 条测试全过。

## 4. RED → GREEN

RED（DTO 已建、handler 未迁移，临时 `#[allow(dead_code)]`）：
`dto_contract_person_brief_handlers_use_dto ... FAILED`（8 passed / 1 failed）。

GREEN：`test result: ok. 13 passed; 0 failed`（含既有 PersonCardRow 的 8 条）。

## 5. 注入反证

把 `from_row` 的 `email` 读成 `mobile`：

```
test ...dto_contract_person_brief_from_row_columns_match_fields ... FAILED
assertion `left == right` failed
test result: FAILED. 4 passed; 1 failed
```

还原后 `restored_sha256=BDCEB982EE276D5C4E57B94F2EFE73509750AAC58DBBE4A6CE71A3B528DC0595 matches_original=True`。

## 6. survey 前后

| 指标（organization_assemble_control） | 前 | 后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 39 | 36 |
| 唯一键集 | 20 | 19 |

三份 `field_inventory_snapshot.py --check` 全部 0/0/0 且计数未变
（surface 685/539/65/174；cms 277/166/101/506；mcp 4/0/0/16）。

## 7. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p organization_assemble_control`（一次性 PG 55474，已删） | 0（lib 224 passed；集成 1/2 passed） |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 8. 限制

- 收益是同一形状复用 3 处（投影已是最小集）。
- 未在浏览器实点；契约是源码级 + 编译期断言。
- DTO 名与既有 DTO 的前缀关系会影响别人的子串计数守卫，命名时需避开（见 §3）。
