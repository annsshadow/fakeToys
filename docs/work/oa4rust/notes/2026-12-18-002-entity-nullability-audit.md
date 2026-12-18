# oa4rust 实体 Option<T> × DDL 可空性对齐扫描（P2-2 / t292）

- 日期：2026-12-18
- 工具：`oa4rust/backend/scripts/entity_nullability_audit.py`
- 基线：`oa4rust/backend/scripts/entity_nullability_audit.snapshot.json`
- 范围：纯扫描 + 报告，不改 `crates/` 业务代码。

## 为什么

`#[derive(DeriveEntityModel)]` 实体字段的可空性与 DDL 不一致时不会 panic（t259：SeaORM 返回 `DbErr`），
但会拖到运行期才暴露：

- **A 类：列可空、字段非 `Option<T>`** → 读到 NULL 行即解码失败，列表/详情整段报错；
- **B 类：列非空、字段 `Option<T>`** → 不致命，但「这列到底可不可空」在代码里失真（插入 None 会被 DB 拒，而不是类型层面提前拦住）；
- **? 类：实体字段在迁移里找不到列** → 表/列缺失或命名口径漂移。

此前没有任何扫描回答这个问题（`scan_entity_column_mismatch.py` 只比类型兼容性，不看可空性）。

## 做法与口径

1. Rust 侧：剥掉注释后，扫描 `crates/*/src/**/*.rs`（跳过测试目录），找出真实
   `#[derive(... DeriveEntityModel / FromQueryResult ...)] pub struct`，解析
   `#[sea_orm(table_name = "...")]`、`#[sea_orm(column_name = "...")]`、`#[sea_orm(primary_key)]`
   与字段类型（`Option<T>` 判定可空）。
   - 字段名到列名遵循 SeaORM 宏的实际规则：`type_` 这类带尾下划线的关键字转义字段映射到 `type`
     （`sea-orm-macros/derives/entity_model.rs`：`original_field_name.to_snake_case()`，
     migrations/043 就是按这个口径把 `type_` 改名成 `type`）。
2. DDL 侧：直接复用 `scripts/row_type_audit.py` 的 `parse_migrations`（同一套口径：跳过
   `_rollback.sql` 与 `archive/`，按 ALTER 演进类型/NOT NULL/DEFAULT），并补两处建模修正：
   - 表级 `PRIMARY KEY (a, b)` → 列标 NOT NULL（PG 语义；行类型解析器只认行内 PK）；
   - 「条件 ALTER 先把表预建成只有 ALTER 列」的假象：某表在其**首个 CREATE** 之前已被
     `IF EXISTS ... ALTER TABLE` 建出条目时，CREATE 会被 `IF NOT EXISTS` 逻辑整条跳过
     （实测 012 → 029 的 `x_script` / `x_application` 丢了 14 列）。只在该表首个 CREATE 上补缺列，
     之后的 `CREATE ... IF NOT EXISTS` 一律不补，避免复活被 RENAME/DROP 的旧列。
3. `--check`：与基线快照比对；新增、消失、过期豁免、无理由豁免任一出现即 exit 1。
   豁免必须有非空理由，且必须仍是当前不一致。

## 真实仓库结果（可复现）

命令：

```
cd oa4rust/backend && python scripts/entity_nullability_audit.py --check
```

输出（原文，exit 0）：

```
[A] nullable_column_non_option  crate=cms_express struct=Model field=xapp_id col=app_id table=x_cms_view ddl=VARCHAR(255) NULLABLE rust=String (backend\crates\cms_express\src\entities\cms_view.rs)
[A] nullable_column_non_option  crate=file_core_entity struct=Model field=length col=length table=file_file ddl=BIGINT NULLABLE DEFAULT rust=i64 (backend\crates\file_core_entity\src\entities\file_file.rs)
[A] nullable_column_non_option  crate=file_core_entity struct=Model field=reference_type col=reference_type table=file_file ddl=VARCHAR(100) NULLABLE DEFAULT rust=String (backend\crates\file_core_entity\src\entities\file_file.rs)
# 扫描到 35 个实体 / 228 个字段（可映射列 228，无 table_name 0；DDL 表 385，表级 PK 补标 NOT NULL 0，前置 ALTER 预建表补列 14）
# 不一致：A 可空列/非 Option 3，B 非空列/Option 0，缺列 0，合计 3
# --check OK：与基线一致（当前 3 条不一致，已豁免 0 条）
```

- 扫描器确实看见了实体：**35 个实体 / 228 个字段**，全部映射到 DDL 列。
- 任务口径里的「36 个」：grep `DeriveEntityModel` 命中 36 行，其中 1 行是
  `crates/orm/src/lib.rs` 的文档示例（注释，已剥离），真实体 **35** 个。
- 3 条不一致都是 **A 类**（真实风险，属业务代码，按本任务边界未改）：
  1. `cms_express` · `x_cms_view.app_id`（`VARCHAR(255)` 可空）↔ 字段 `xapp_id: String`（`column_name = "app_id"`）；
  2. `file_core_entity` · `file_file.length`（`BIGINT` 可空、有 DEFAULT）↔ 字段 `length: i64`；
  3. `file_core_entity` · `file_file.reference_type`（`VARCHAR(100)` 可空、有 DEFAULT）↔ 字段 `reference_type: String`。
  DEFAULT 不豁免：只作用于省略该列的 INSERT，显式写 NULL 仍可落库。

## 自检与注入证伪

命令：

```
cd oa4rust/backend && python scripts/entity_nullability_audit.py --self-test
```

`# self-test OK`，exit 0。夹具 1 实体 / 4 字段，覆盖：A 类点名、B 类点名、`column_name` 别名映射、
表级 PK 不误报、基线通过、带理由豁免通过、无理由豁免被拒、过期豁免被拒、注入后必红。

注入前后原文（同一 `--check` 逻辑）：

```
# 注入前
# --check OK：与基线一致（当前 2 条不一致，已豁免 0 条）

# 注入后（实体加 pub raw_count: i64，迁移加 ALTER TABLE x_demo ADD COLUMN raw_count TEXT）
[NEW] nullable_column_non_option|demo_crate|Model|raw_count|raw_count
# 基线漂移：新增 1 / 消失 0 / 过期豁免 0 / 无理由豁免 0；基线与当前不一致 1 条
```

## 限制 / 未做

- 词法级扫描，不做宏展开；`FromQueryResult` 当前仓库为 0 个，已支持但没有实例覆盖。
- 只解析顶层 `migrations/*.sql`（与运行时一致，跳过 `_rollback.sql` 与 `archive/`）。
- `?` 缺列类不计入 A/B 判定；基线里当前为 0。
- 若实体字段用了非常规的 `column_name` 或 DDL 由动态 SQL 生成，扫描会漏；这类情况应靠 `--check` 的漂移告警暴露。
- 本任务不改 `crates/` 业务代码：3 条 A 类不一致已进基线，修业务代码后需 `--write` 更新基线。
- 未 git add/commit/push。
