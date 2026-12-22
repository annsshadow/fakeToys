# SQL 注入面审计：拼接进 SQL 的外部数据（t605）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/*/src`（排除 `tests*`、生成文件）
- 结论：**未发现把请求数据拼进 SQL 的位置；零代码改动**（本 note 之外未写仓库）。

## 1. 方法（脚本，可复现）

1. 取所有 `format!("…")` 字符串含 SQL 关键字（SELECT/INSERT/UPDATE/DELETE/FROM/WHERE/ORDER BY/GROUP BY/LIMIT/OFFSET/JOIN/SET）且带 `{}` 占位符的位置。
2. 用括号配对取 format! 实参，列出被插值的表达式。
3. 定位所在函数体，标记函数内是否有请求提取器（`Json(` / `Query(` / `Path(` / `body.get` / `query.get`）。
4. 对插值来源逐类核对：常量/内部枚举 → 安全并说明；来自请求 → 候选，再看是否绑定或白名单。

规模：**54 个文件、271 处 SQL-format 拼接**，其中 **144 处**位于含请求提取的函数里。

## 2. 分类证据

| 插值来源 | 例子 | 判定与判据 |
|---|---|---|
| `owner_scope(&["creator"], "$2")` 等 | attendance lib.rs:546/2169/2333/2691/2868/2996/4147 | **安全**：`owner_scope(owner_cols: &[&str], actor_ph: &str)`（lib.rs:215-229）只拼接**调用点字面量**列名与 `$N` 占位符，值由 bind 传入 |
| keyset 分页谓词 `keyset_next_where(&ks)` / `ks.predicate(false)` / `date_keyset("x_attendance_statisticshow", WORK_DATE_COL)` | attendance lib.rs:893/930/2381/2449/3207… | **安全**：`KeySet<'static>` 的 `table/columns/tiebreak` 都是 `&'static`，比较符来自 `SortDir` 枚举（shared_db/src/db/keyset.rs:153-164 `predicate`、:168+ `order_by`） |
| 表名 `{table}` | attendance lib.rs:238/4265/4291；cms lib.rs:8345/8364；cms_core_entity:515；general:96；queryview_u4:549 | **安全**：都是私有 helper 的 `table: &str` 参数，调用点传字面量（例：`owned_read_row_exists(&client, "x_attendance_admin", …)` 8 个调用点全是字面量；`u4_metadata_query` 的注释与调用点亦同） |
| `{sql}` / `{next_where}` / `{owner_clause}` / `{person_flag_clause}` | 多处 | **安全**：由上面的静态子句/常量拼成，不含请求值；值一律 `$N` 绑定 |
| 测试文件里的拼接 | cms/security_gate_tests.rs 等 | 测试代码，不属请求面（本审计排除，但如实标注） |

**候选验证**：没有需要构造 `'` / `) ;--` 请求的候选，因为没有任何一处把请求值放进 SQL 文本。参数值全部走 `$N` + `&[…]` bind。

## 3. 已知安全白名单的判据

- 列名：调用点写死为 `&["creator"]`、`&["person_id"]` 这类字面量切片；
- 表名：私有 helper 参数，调用点字面量（抽检 8 处）；
- ORDER BY：`SortDir` 枚举决定 `ASC/DESC`，列来自 `&'static [KeyColumn]`；
- LIMIT/OFFSET：作为 `$N` 绑定（例：`LIMIT $6 OFFSET $7`）。

## 4. 限制

- 词法 + 人工判定，非数据流分析；`table`/列名参数只抽检了代表调用点，未穷举全部调用者。
- 宏展开体、运行时拼接（如 `format!` 后再 `push_str` 用户输入）只能通过后续人工读代码覆盖；本轮扫描包含 `format!` 主体，未发现此类。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 见任务回报 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 见任务回报 |
| `cargo +1.100.1 fmt --check` | 见任务回报 |
| `node scripts/check-docs-integrity.mjs` | 见任务回报 |

未碰 `.local.keys`，未 git add/commit/push。
