# t970 oa4rust 迁移审计（编号连续性 / 幂等 / 回滚 / 索引冲突）

- 日期：2026-12-21
- 任务：t970（work，attempt 2，attempt 1 作废）
- 范围：`oa4rust/backend/migrations/`、`oa4rust/backend/scripts/check_migration_order.py`、`oa4rust/backend/scripts/migration_allowlist.json`、`oa4rust/backend/crates/shared_db/src/migrate.rs`。只读审计 + 本 note，零代码/迁移改动。
- 结论先行：**迁移系统治理良好，无真问题需修复**。四类候选（跳号、正向重号、无回滚、索引重名）全部为已治理或无害；非幂等候选均为正则误判或执行器 tracking 下不会重放。不新增空迁移、不改历史迁移语义、不改检查脚本。

## 1. 审计口径

- 迁移目录共 **239 个 `.sql`**：编号 `min=001`、`max=125`、`distinct_nums=122`。
- 编号按文件名字典序由执行器 `run_migrations_inner` 依次应用（见 §5），故「编号连续」不是正确性的必要条件；审计真正要拦的是**重号**（同一编号两个正向文件 → 语义覆盖/漂移）与**孤儿回滚**（rollback 无同号正向配对）。
- 判定分四类：A=真缺陷需修；B=已治理（allowlist 登记 + 检查脚本棘轮）；C=无害（幂等/口径如此，非问题）；N=正常。

## 2. 编号连续性（跳号）

| 类别 | 对象 | 判定 | 依据 |
|---|---|---|---|
| C | 缺号 `003` / `004` / `073` | 非问题，不改 | 字典序执行不依赖编号连续；补空迁移文件会与 t969 新增的 `125_automation_outbox` 之后的新编号分配冲突，且空迁移本身无语义。缺号是历史命名选择，非缺陷。 |

## 3. 正向重号（检查脚本已治理）

| 编号 | 正向文件 | 判定 | 依据 |
|---|---|---|---|
| 006 | 2 个正向 | B（allowlist 登记） | `migration_allowlist.json` 逐文件登记并写明理由；`check_migration_order.py` 基线绿，self-test 注入同号副本必红。 |
| 007 | 3 个正向 | B（同上） | 同上。 |
| 038 | 2 个正向（含 `038_add_program_agent_app_meta`） | B（同上） | 同上。 |
| 089 | 2 个正向 | B（同上） | 同上。 |

- 检查脚本基线输出：`OK: …（正向 127 / 回滚 112（配对 112，仅正向 15，仅回滚 0）；正向重号 4 组（allowlist 4 组））` —— 4 组重号与 allowlist 4 组一一对应，无未登记重号。
- 回滚文件与正向同号是**配对**，不计入正向重号。

## 4. 回滚配对（无回滚的正向迁移，已治理）

| 类别 | 对象 | 判定 | 依据 |
|---|---|---|---|
| B | 15 条仅正向无回滚：`001`/`002`/`005`/`006`×2/`007`×3/`008`/`015`/`016`/`021`/`038_add_program_agent_app_meta`/`049`/`107` | 已治理，非缺陷 | 全部登记在 `migration_allowlist.json` 的 `forward_without_rollback_baseline`；回滚运行器 `plan_rollback` 对**待回滚**的迁移要求同号 `*_rollback.sql`，缺则拒绝，故这些正向-only 迁移不可回滚是被显式背书的约束，不是漏配。 |

## 5. 事务性（执行器口径，非迁移文件问题）

- `run_migrations_inner`（`crates/shared_db/src/migrate.rs`）对每条未应用迁移在 `client.transaction()` 内 `batch_execute` + `INSERT schema_migrations` + `commit`（约 line 329-354）。因此正向迁移 SQL 文本内**没有** `BEGIN/COMMIT` 不影响原子性。
- 早期若干迁移 SQL 内自带 `BEGIN/COMMIT`（如 010/011），属历史写法，已被外层事务覆盖，不改。

## 6. 幂等 / 非幂等候选逐条定性

| 文件 | 可疑形态 | 判定 | 依据 |
|---|---|---|---|
| `011_normalize_schema.sql` | `DO $$ … IF EXISTS … ALTER TABLE … RENAME …` + `BEGIN/COMMIT` | C（幂等） | 正则只看 `ALTER` 字面量，误判。`DO $$` 块内 `IF EXISTS` 守卫保证重放为空操作。 |
| `124_drop_redundant_prefix_indexes.sql` | `DROP INDEX …`（4 条） | C（幂等） | 实为 `DROP INDEX IF EXISTS`，正则未覆盖 `IF EXISTS`，误判。 |
| `116_o10_fix_office_word_flag_type.sql` | `ALTER COLUMN … TYPE` / `DROP DEFAULT` | C（重放 no-op） | 首次执行成功；重放 boolean→text 已完成、`::text` 再转是恒等，无副作用。 |
| `109_add_attendance_pk.sql` | `ADD PRIMARY KEY`（PG 无 `IF NOT EXISTS`）+ `UPDATE NULL` / `DELETE` 重复 | C（tracking 下不重放） | 严格说 `ADD PRIMARY KEY` 不幂等，但见 §7：执行器对已应用迁移**不重放**；迁移注释亦声明正常路径 UPDATE/DELETE 为空操作。在正常启动/回滚路径无重放窗口。 |

## 7. 执行器 checksum tracking（「非幂等 DDL 重放失败」判据为何不成立）

- 每条迁移算 sha256，与 `schema_migrations` 表比对：
  - 已应用且 checksum 相同 → `ChecksumDriftAction::SkipUnchanged` 直接跳过，**不重放**（约 line 294-299）。
  - checksum 漂移 → 默认 `Fail` 拒绝启动；显式 `MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1` 也只更新 checksum，**不重放**（约 line 300-322）。
  - 未应用 → 事务内执行并登记（§5）。
- 结论：只要是「已应用迁移」，任何启动路径都不会再次执行其 SQL，故 §6 中唯一真正不幂等的 `109 ADD PRIMARY KEY` 无重放窗口。这不是缺陷，是 tracking 设计目标本身。

## 8. 索引重名冲突（精确核对）

| 索引名 | 出现位置 | 判定 | 依据 |
|---|---|---|---|
| `idx_x_cms_commend_doc` | `023_create_cms_assemble_tables.sql:261`、`024_create_gap_closure_tables.sql:31`，均 `CREATE INDEX IF NOT EXISTS … ON x_cms_commend(doc_id)` | C（幂等无害） | `IF NOT EXISTS` 保证第二次创建是 no-op；`124` 又 `DROP INDEX IF EXISTS`，`124_rollback` 重建，链条一致。 |
| `idx_x_org_identity_person` | `066_org_express_u2_columns.sql:9`、`069_org_control_u2_columns.sql:20`，均 `CREATE INDEX IF NOT EXISTS … ON x_org_identity(person_id)` | C（同上） | 同上。 |

- 全量核对后同名 `CREATE INDEX` 只有上述 2 组；均带 `IF NOT EXISTS`，无「同名不同定义导致行为分歧」的情形。

## 9. 检查脚本与 self-test（本单是否需补断言的判定）

- `python scripts/check_migration_order.py` → `EXIT=0`（基线绿）。
- `python scripts/check_migration_order.py --self-test` → `EXIT=0`，三段注入均按预期：
  - 注入同号副本 `001_create_auth_tables_selftest_duplicate.sql` → exit=1，`正向迁移编号重复 001`。
  - 注入孤儿回滚 `999_selftest_orphan_rollback.sql` → exit=1，`回滚文件没有同号同名正向配对`。
  - 清理临时副本 → exit=0；`PASS：基线绿、注入同号副本/孤儿回滚后必红`。
- 判定：**不补断言**。重号、回滚配对、allowlist 过时三类已有真判定 + self-test 牙齿；跳号/索引重名/非幂等候选经本审计定性为 C 类无害，为其新增检查会产生大量误报并制造与 allowlist 无关的新基线，得不偿失。

## 10. 门禁结果（如实记录，含非本单引入的红）

| 门禁 | 命令 | 结果 |
|---|---|---|
| 迁移顺序基线 | `python scripts/check_migration_order.py` | **passed** EXIT=0 |
| 迁移顺序 self-test | `python scripts/check_migration_order.py --self-test` | **passed** EXIT=0（3 注入按预期红/绿） |
| 本单相关 crate 编译 | `cargo check -p shared_db`（迁移执行器所在 crate） | **passed** EXIT=0（Finished dev in 34.17s） |
| field inventory — surface（默认） | `python scripts/field_inventory_snapshot.py --check` | **passed** EXIT=0（handlers=685 selects=539 serialized_keys=81 unbacked_keys=97 unused_columns=46 unparsed=174；46 与我 t938 终账一致） |
| field inventory — mcp_server | `… --source crates/mcp_server/src --snapshot field_inventory.mcp_server.snapshot.json --crate mcp_server --check` | **passed** EXIT=0 |
| field inventory — cms_assemble_control | `… --crate cms_assemble_control --check` | **failed** EXIT=1，DRIFT 7 项（`list_from_table` / `list_from_table_filtered` 的 `count`/`data` serialized_keys 与 `data` unbacked_keys 变化；summary 计数 186/121/238 vs 快照 184/119/236） |
| field inventory — attendance_assemble_control | `… --crate attendance_assemble_control --check` | **failed** EXIT=1，DRIFT 7 项（`unused_columns` 115 vs 109；`attendanceappealInfo_filter_list_id_next_count` 少 `creator`、`v2_shift_get` 少 `create_time/operator/properties_json/update_time`） |
| workspace 全量编译 | `cargo check --workspace --all-targets` | **failed** EXIT=101，`processplatform_service_processing/src/automation_outbox.rs:310` `E0596 cannot borrow client_a as mutable` |
| docs 完整性 | `node scripts/check-docs-integrity.mjs` | **passed** EXIT=0（58 solutions / 失效 0 / 临时产物 0） |

**两项 failed 的归属说明（非本单引入，未擅自修）**：

- `cargo check --workspace --all-targets` 的失败点是 `crates/processplatform_service_processing/src/automation_outbox.rs:310`，该文件在 `git status` 为 `??`（未跟踪），属 t969/t972 审批自动化地基的他人并行工作；本单审计范围内的迁移文件、`check_migration_order.py`、`migration_allowlist.json` 在 `git status` 中均无改动。
- cms / attendance 两份 snapshot 的 DRIFT 来自各自 crate 源码的并行改动未同步快照（工作区另有他人在改 `processplatform_service_processing` 等）；本单零源码改动，未生成也未 `--write` 覆盖任何快照。
- 结论：本单相关的门禁（迁移脚本基线+self-test、shared_db 编译、surface+mcp 两份 snapshot、docs-integrity）全绿；两项红属于他人进行中工作，按「不越界、Fail loud」如实记录，不假装绿、不代为修复。

## 11. 结论与建议

- 迁移正确性四个维度均无真缺陷：编号跳号是命名选择；重号 4 组与仅正向 15 条已被 allowlist + 检查脚本棘轮治理；索引重名均 `IF NOT EXISTS` 幂等；非幂等候选在 checksum tracking 下无重放窗口。
- 不改任何迁移、检查脚本、allowlist 或源码；本 note 为唯一交付。
- 后续如团队决定消除跳号或为索引重名去重，应先与 t969 之后的编号分配协调，并走 `--write` 重生成快照 + 更新 allowlist 的正规流程，不在本次审计范围内。
