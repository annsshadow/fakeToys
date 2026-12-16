# 字段清单 unparsed=7 逐条定性（t75）

## 背景与结论

`scripts/field_inventory_snapshot.py` 的快照当前有 7 条 `unparsed`。本轮逐条读源码，判定每条属于「诚实不可静态解析」还是「还能修」（如被同名变量遮蔽的常量、可静态确定的局部变量）。

**结论：7 条全部是真实的动态结构**——参数化的表名/列名（`format!` 投影）或来自运行时数据的 map 键，没有一条属于「同名变量遮蔽常量」或「可静态确定的局部变量」这类可通过改脚本静态收敛的情形。因此不改脚本、不改快照；重生成快照与现有快照逐字节一致（`IDENTICAL`），证明现有快照已是最新。

这 7 条保留为 unparsed 是脚本 fail-loud 设计的正确行为：动态投影/动态键无法在静态扫描期确定列名或序列化键，若强行猜测会污染 `serialized_keys` / `select_columns` 并产生假背书。

## 逐条定性

### 1. `scope=filter_attr_options` — 动态 SELECT 投影

- reason：`无法解析的 SELECT：dynamic SELECT projection (format!/placeholder)`
- 源码：`crates/processplatform_assemble_surface/src/guards.rs:200` 的 `pub(crate) async fn filter_attr_options(client, table: &'static str, value_col: &'static str, name_col: &'static str)`。
- 投影（`guards.rs:211-215`）：`let sql = format!("SELECT {value_ident} AS v, MAX({name_ident}) AS n, COUNT(*) AS c FROM {table} WHERE ... GROUP BY ...")`，其中 `value_ident` / `name_ident` 由 `format!("\"{value_col}\"")` 构造。
- 调用点表名/列名跨多值变化：`read.rs:73/77/81`、`readcompleted.rs:55/65/69`、`review.rs:130/134/138` 与 `175/179/183`、`task.rs:74/78/82/86`、`taskcompleted.rs:55/65/69/79`。
- 判定：**诚实不可静态解析**。投影列名是函数入参，跨调用点不同，无法收敛为单一静态列集合。

### 2. `scope=openapi_get` — 动态 map 键

- reason：`map.insert 的序列化键不是字面量`
- 源码：`crates/processplatform_assemble_surface/src/openapi.rs:7` 的 `pub async fn openapi_get()`。
- 插入点：`openapi.rs:13` `item.insert(m, Value::Object(...))`、`openapi.rs:15` `path_items.insert(path, Value::Object(item))`。`m` / `path` 来自 `u2_collect_routes(include_str!("routes.rs"))` 的运行时路由数据，键是 HTTP method 与路径。
- 判定：**诚实不可静态解析**。序列化键来自运行时路由数据，不是字面量也不是可静态确定的局部变量。

### 3. `scope=review_u2_filter_create_entry` — 动态 SELECT 投影

- reason：`无法解析的 SELECT：dynamic SELECT projection (format!/placeholder)`
- 源码：`crates/processplatform_assemble_surface/src/review.rs:657`。
- 内部辅助（`review.rs:664`）`async fn distinct_list(client, col: &str, me: &str)`：`review.rs:669-673` `let sql = format!("SELECT DISTINCT {col} AS value FROM \"pp_c_review\" WHERE ... {col} IS NOT NULL ... ORDER BY 1")`。调用点 `review.rs:683("xapplication")`、`684("xprocess")`；`month_sql` 本身静态，但整体 handler 因 `distinct_list` 的动态投影被记为 unparsed。
- 判定：**诚实不可静态解析**。`col` 为函数入参，投影列随调用点变化。

### 4. `scope=u2_attr_group_counts` — 动态 SELECT 投影

- reason：`无法解析的 SELECT：dynamic SELECT projection (format!/placeholder)`
- 源码：`crates/processplatform_assemble_surface/src/u2_support.rs:1073` 的 `pub(crate) async fn u2_attr_group_counts(pool, table, value_col, name_col, person_scope)`。
- 投影（`u2_support.rs:1089-1092`）：`SELECT "{name_col}" AS name, "{value_col}" AS value, COUNT(*)::bigint AS cnt FROM {table} {scope_clause} GROUP BY 1,2 ORDER BY 1 NULLS LAST`。
- 判定：**诚实不可静态解析**。表名与两个列名均为入参。

### 5. `scope=u2_attr_month_counts` — 动态 SELECT 投影

- reason：`无法解析的 SELECT：dynamic SELECT projection (format!/placeholder)`
- 源码：`crates/processplatform_assemble_surface/src/u2_support.rs:1112` 的 `pub(crate) async fn u2_attr_month_counts(pool, table, col, person_scope)`。
- 投影（`u2_support.rs:1123-1126`）：`SELECT SUBSTRING("{col}" FROM 1 FOR 7) AS name, ... FROM {table} {scope_clause} GROUP BY 1 ORDER BY 1`。
- 判定：**诚实不可静态解析**。表名与列名均为入参。

### 6. `scope=u2_build_attribute_wo` — 动态 map 键

- reason：`map.insert 的序列化键不是字面量`
- 源码：`crates/processplatform_assemble_surface/src/u2_support.rs:1148` 的 `pub(crate) async fn u2_build_attribute_wo(pool, table, groups: &[(&str,&'static str,&'static str)], months: &[(&str,&'static str)], person_scope)`。
- 插入点：`u2_support.rs:1157-1162` `wo.insert(label.to_string(), Value::Array(u2_attr_group_counts(...)))`、`1164-1169` `wo.insert(label.to_string(), Value::Array(u2_attr_month_counts(...)))`；`label` 来自 `groups` / `months` 切片入参。调用点 `u2_support.rs:1494` 经宏传入不同 `$table` / `$groups` / `$months`。
- 判定：**诚实不可静态解析**。序列化键来自运行时切片入参，非字面量。

### 7. `scope=u2_check_owner` — 动态 SELECT 投影

- reason：`无法解析的 SELECT：dynamic SELECT projection (format!/placeholder)`
- 源码：`crates/processplatform_assemble_surface/src/u2_support.rs:34` 的 `pub(crate) async fn u2_check_owner(pool, table, owner_col, id, person_unique)`。
- 投影（`u2_support.rs:42`）：`let sql = format!("SELECT {} FROM {} WHERE id = $1", owner_col, table)`。调用点跨表：`attachment.rs:97/205/1203`、`snap.rs:32/65/433`、`u2_support.rs:776/886/1307("pp_c_attachment","xperson")`、`workcompleted.rs:717`。
- 判定：**诚实不可静态解析**。投影列与表名均为入参。

## 为什么脚本不能"修"这些

- `field_inventory_snapshot.py:568-569` `_projection_column`：`if re.search(r"\{[^}]*\}|\$\{", item): raise SqlParseError("dynamic SELECT projection (format!/placeholder)")`。任何含 `{...}` 的投影项都进 unparsed——这是刻意设计，防止把运行期才知道的列名当成静态背书。
- `field_inventory_snapshot.py:1378-1392` `_scan_inserts`：键非字面量时，仅当 receiver 属于白名单（`m` / `map` / `item` / `path_items` / `obj` / `out` / `wo` / `result`）才记 `map.insert 的序列化键不是字面量`（避免 `HashSet::insert` 噪声）。第 2、6 条命中白名单是正确行为。
- 移除或放宽这些校验会让 self-test 第 4 步（动态投影 handler 必须进 unparsed）与第 9b 步（投影占位不可静态确定时 fail-loud）退化——这两步当前均为 `RED as required`，是清单可信度的守卫。

## 门禁（本轮实测）

- `python scripts/field_inventory_snapshot.py --check` → exit=0，`field-inventory: OK (handlers=557, selects=541, serialized_keys=81, unbacked_keys=103, unused_columns=328, unparsed=7)`。
- `python scripts/field_inventory_snapshot.py --self-test` → exit=0，9/9 注入步骤全部 `RED as required`，末行 `PASS`。
- 重生成快照 `--write --snapshot _t75_regen.json` 与 `scripts/field_inventory.snapshot.json` 比较结果 `IDENTICAL`；临时文件已删除。

本轮未改任何业务代码，未改脚本，未改快照；仅新增本说明文档。
