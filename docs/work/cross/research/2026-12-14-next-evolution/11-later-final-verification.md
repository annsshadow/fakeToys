# 11 · Later 清单终验报告（C3/C7/C8/C10/C18）

> 类型：独立终验（verification 质量门禁；只读，不改实现、不改测试、不改工作树，唯一写入为本文件）。
> 任务：AgentTeams `later-completion` / t11（verifier），attempt `8855422c-9a62-48b3-af52-2838146ef075`。
> 基线：`opt1000/laiyipao-r660` HEAD `9af3afa612fc`（2026-12-15）；被验对象是团队未提交的工作树（`git status` 163 条、108 个文件 +550/−45099），不是某个提交。
> 输入：t2–t10 的任务契约与交付报告（`.agent-teams/later-completion/team.json`，只读）、`09-roadmap-final.md` §5 Later、`10-later-completion-recon.md`。
> 口径：所有 Rust 命令带 `+1.100.1`（`rust-toolchain.toml` 钉死）。能复跑的命令一律在本机复跑并记录 exit code；不能复跑的（Windows 链接上限、真实 DB 之外的 CI 环境）逐条列出，**SKIP 不算通过**。本文件不含真实主机、域名、凭据或私钥路径。

---

## 0. 结论

**verdict: `needs_revision`**

> **第二轮（t13）更新**：t12 已修复 V-1/V-2/V-3/V-4/V-7，V-5/V-6 由 captain 处置。复跑契约 4 条 verify 与文档完整性门禁全部通过，C3 终态独立性不变 → **第二轮 verdict: `pass`**（残留跟进项 V-2b/V-1b 见 §10.3）。§0 其余内容为第一轮记录，保留作历史。

五个 Later 项的**实质交付全部可独立复现**（含 t10 的一次性数据库演练，已由本终验真实重跑），C3/C7 的结构性声明（纯搬迁、无遗漏、路由零变化）也独立成立；但最终树仍有一处**声明的 fmt 门禁为红**（`taskcompleted.rs:1156`，CI 的 `cargo fmt --all -- --check` 会失败），另有一处**未守护的线上 JSON 行为差异**（DTO 把 legacy 的 `""` 改成 `null`）和若干**证据/计数/范围类瑕疵**。按「全部满足才 pass」的标准，不能给 pass。

| # | severity | 摘要 |
|---|---|---|
| V-1 | medium | t2 契约要求的 `fmt -p processplatform_assemble_surface` 在最终树为红 |
| V-2 | medium | DTO 空值语义由 legacy `""` 变为 `null`，`dto_contract` 不覆盖 |
| V-3 | low | t8 报告基线计数不准（696 vs 实际 699；实际减少 24 而非 21） |
| V-4 | low | t2 声称的每批快照 `snap2..snap7b` 不存在，逐批 revert 不可复现 |
| V-5 | low | t5/t10 的 verify 命令在 C7 拆分后已过期（`cargo test -p shared migrate` 跑 0 个测试） |
| V-6 | low | `Cargo.lock` 被修改，而 t9 的 inScope 未列它 |
| V-7 | medium | 契约 Verify `node scripts/check-docs-integrity.mjs` 为红：solutions 文档引用了已迁移的 `shared/src/response.rs` |

无 blocker 级 finding：没有发现功能倒退、字段丢失、路由变化或未提交的凭据。

---

## 1. 复核方法与范围

- **证据来源**：逐项读任务契约（team.json）与 t2–t10 的交付报告，然后对每一项独立复跑 verify 命令，并用自写脚本对报告中的结构性声明做独立比对（fn 多重集、DTO 字段契约、schema 指纹）。
- **工作树范围**：`git status --porcelain` / `git diff --stat` 全量核对（见 §4）；未改动任何文件，唯一新增是本报告。
- **数据库类证据**：本机无现成 OA4Rust 库，自建一次性 `postgres:16-alpine` 容器（loopback、占位口令）重跑 t10 的演练测试与 schema 比对，而不是采信报告文字。
- **环境**：cargo 1.100.1（另装）、node v24.20.0、pnpm 11.25.0、go 1.26.3、Python 3.12.10、Docker 29.10.1。

---

## 2. 复跑矩阵（本机实测）

| 任务 | 命令（要点） | exit | 关键输出 |
|---|---|---|---|
| 全工作区 | `cargo +1.100.1 check --workspace --all-targets` | **0** | 仅 manifest unused-dependency 警告 |
| t2 | `cargo check -p processplatform_assemble_surface --all-targets` | **0** | — |
| t2 | `cargo clippy -p processplatform_assemble_surface --all-targets -- -D warnings` | **0** | — |
| t2 | `cargo fmt -p processplatform_assemble_surface -- --check` | **1** | `Diff in .../src/taskcompleted.rs:1156` |
| t2 | `wc -l crates/processplatform_assemble_surface/src/lib.rs` | 0 | **401** 行（≤800 满足；t2 报 400，t8 追加 `mod dto;`） |
| t3 | `python scripts/field_inventory_snapshot.py --check` | **0** | handlers=555 selects=524 serialized_keys=79 unbacked_keys=111 unused_columns=5231 unparsed=26（26 条 WARN） |
| t3 | `python scripts/field_inventory_snapshot.py --self-test` | **0** | 4/4 PASS：注入 SELECT 列→DRIFT exit 1；注入序列化键→exit 1；注入不可解析 handler→unparsed 新增 exit 1；无残留 |
| t4 | `cargo test --no-run -p shared -p shared_testkit -p auth` | **0** | 4 个 Executable |
| t4 | `cargo tree -p oa4rust -e features` 门禁 | **0** | `TREE_VERIFY_OK`：shared 只有 `default`，无 `testing` |
| t5 | `python scripts/check_migration_order.py` | **0** | 正向 122 / 回滚 107；配对 107、仅正向 15、仅回滚 0；正向重号 4 组 = allowlist 4 组 |
| t5 | `python scripts/check_migration_order.py --self-test` | **0** | 同号副本 001 → exit 1；孤儿回滚 999 → exit 1；清理后 exit 0 |
| t5/t10 | `cargo test -p shared migrate`（契约原文） | 0 | **running 0 tests**（58 filtered out）——命令已过期，见 V-5 |
| t5/t10 | `cargo test -p shared_db migrate`（等价命令，带 DB） | **0** | **7 passed; 0 failed**，含 `checksum_drift_fails_loud_by_default_and_needs_explicit_escape`、`rollback_to_target_then_replay_restores_schema` |
| t6 | SDK `pnpm typecheck` | **0** | — |
| t6 | mobile `pnpm typecheck` | **0** | — |
| t6 | mobile `pnpm test` | **0** | 133 文件 / **930 tests passed** |
| t6 | mobile `pnpm build:h5` | **0** | `DONE Build complete` |
| t7 | `go test ./internal/httpapi/ -run Baseline` | **0** | ok 0.035s |
| t7 | `go test ./cmd/alertcheck/...` | **0** | ok 0.076s |
| t7 | `go run ./cmd/alertcheck -in cmd/alertcheck/testdata/alertcheck_sample.json` | **0** | 5 项全 ok，summary ok=5 |
| t7 | `go vet ./cmd/alertcheck ./internal/httpapi` | **0** | — |
| t8 | `cargo check -p processplatform_assemble_surface --all-targets` + 字段清单 `--check` | **0** | 同 t2/t3 |
| t8 | `cargo test -p processplatform_assemble_surface dto_contract` | **101** | 链接失败 `export ordinal too large: 78491`（printpdf/MinGW 既有上限，非断言失败）→ 以独立复刻的字段契约脚本替代验证 |
| t9 | `cargo test -p shared -p shared_db -p shared_http` | **0** | shared **58** passed、shared_db **142** passed、shared_http **184** passed，0 failed |
| t10 | 一次性 PG 容器内 `cargo test -p shared_db rollback_to_target_then_replay_restores_schema -- --nocapture` | **0** | 1 passed：13 条逆序回滚（120→108）→ 重放 → schema 全量指纹一致 |
| 文档 | `node scripts/check-docs-integrity.mjs` | **1** | 63 份 solutions、67 个 module 路径、51 个正文路径、18 条互链，**失效 1**：`docs/shared/solutions/architecture-patterns/actionresult-9-field-contract.md` 的 module 路径 `oa4rust/backend/crates/shared/src/response.rs` 不存在（C7-S4 已把它移到 `shared_http/src/response.rs`） |

---

## 3. 逐项复核（acceptance vs 实际）

### t2 · C3 拆分链 S1–S7（crate lib.rs ≤800）

- **行数**：29,722 → **401** 行，仅剩 `router()`、`mod`/`pub use`、测试模块声明与 inline `read_my_xread_tests`。✅
- **独立性（自写 Python 多重集比对）**：HEAD 的 4 个生产文件共 808 个顶层 fn 定义（806 唯一）；当前 44 个生产 `.rs`（排除 `dto/` 与 5 个测试文件）也是 808（806 唯一），**LOST={} GAINED={}**。`router()` 与 HEAD 逐字节相同（89 字符），`routes.rs` 及全部测试文件 `git diff` 为空，inline 测试与 HEAD 逐字节相同（6668 字符）。✅
- **test --lib**：Windows 上 printpdf cdylib 链接上限导致无法运行，报告没有宣称 test 通过，符合契约的替代口径。⚠️ 环境限制，不计通过。
- **fmt 门禁**：最终树为红（V-1）。❌
- **每批快照**：`/tmp/libsplit` 只有 `head_lib.rs`、脚本与两个 txt，没有 `snap2..snap7b`（V-4）。⚠️

### t3 · 字段清单快照工具

- `--check` 绿、`--self-test` 4/4 红/绿可证明，26 个不可解析 handler 以 WARN 列出、不静默跳过；未改任何 `.rs`。✅
- 快照数字与当前源码一致（`--check` 通过即为一致性的机器证明）。

### t4 · C7-S1/S2（testing feature + shared_testkit）

- 三条 verify 全部通过（上表）。`shared/Cargo.toml` 的 `testing` feature 默认关闭，shared 自身测试才开；`shared_testkit` 已注册为 workspace 成员；60 个下游 crate 只改 `Cargo.toml` dev-dependencies，源码零修改；`mcp_server` 生产路径只在显式 `OA4RUST_ALLOW_MOCK_DB` 下用 `shared::db::mock_pool()`；孤儿 `process_definition.rs` 已删。✅
- 范围说明：`processplatform_assemble_surface/Cargo.toml` 的一行 testing dev-dep 由 captain 扩入 t2 inScope 后加入（不是 t4 越界）。✅

### t5 · C8-S1/S2（迁移编号 lint + 校验和 fail-loud）

- lint 绿且自测红/绿可证明；4 组正向重号逐文件登记理由；校验和漂移默认失败、仅显式 `MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1` 逃生，对应单测在有库运行中通过。✅
- 契约原文的 verify 命令已随 C7 拆分过期（V-5），等价命令 7/7 通过。
- 无数据库用例在本机 SKIP，报告如实标注，本终验不计为通过。

### t6 · C10（SDK core/vue 边界 + mobile 切换）

- SDK `exports` 含 `.`、`./core`、`./vue`；`core.ts` 只含 api/safeRedirect/types/websocket，`vue.ts` 只含 Vue 相关模块，根入口是两者 re-export。mobile 全部 import 走 `@oa4rust/sdk/core`，无裸 `@oa4rust/sdk`；Vue 3.4.21 / Pinia 2.3.1 未动。四条 verify 全绿。✅

### t7 · C18-S1/S2（告警离线出口 + 激活清单）

- `metrics_baseline.go` 只加导出层，内部 `evaluateBaselineAlerts` 未被复制阈值；`cmd/alertcheck` 的 exit 0/1/2/3、未知字段拒绝、负值/越界/半份 settle 校验、缺样本 `nil` → insufficient_data 均可从代码与测试复现；`deploy/README.md` §6 只有占位符；`config.go` / `cmd/api` / `service` 无 diff。四条 verify 全绿。✅

### t8 · C3-D1..D4（强类型 DTO + 契约测试）

- 24 个 handler 已改为 `ActionResult<Vec<TaskCompletedListRow>>`（6）、`Vec<TaskListRow>`（3）、`Vec<TaskPagingRow>`（3）、`Vec<ReadListRow>`（read 6 + readcompleted 6）。`ActionResult<Value>` 675 处，**实际减少 24**（HEAD 699），满足「至少减少 20」。✅
- `dto_contract` 在本机无法链接（环境限制）；我用 Python 独立复刻 `select_aliases` / `legacy_key` / `assert_fields_match_aliases`：4 个契约字段一一对应，taskcompleted 的 filter 与 paging SELECT 一致，read 与 readcompleted SELECT 一致；TaskListRow 23 字段（含 aux `ppApplicationName` / `ppActivityName` / `ppDueTime`、`process`→`processName`）、TaskPagingRow 9、ReadListRow 17。✅（CI Ubuntu 仍应跑真实测试）
- 未改前端。✅
- 空值语义差异见 V-2；基线计数见 V-3。

### t9 · C7-S3/S4（shared 拆 shared_db / shared_http，shared 退化为 facade）

- workspace check 绿；三个 crate 的测试 58 + 142 + 184 全通过。`shared_http` 依赖 `shared_db`、反向无依赖（无环）；`error` 归 `shared_db` 的理由（db 生产代码返回 `AppError`，且 `impl IntoResponse` 受孤儿规则约束，放 HTTP 层会与 `crud→db` 成环）在报告与代码注释中都有记录。下游经 shared re-export 路径不变，65 个下游 crate 源码零修改。✅
- S3/S4 各自的 revert 演练是实施者证据，终验只做结构复核（见 §6）。
- `Cargo.lock` 因新增 workspace 成员被 cargo 自动更新（V-6）。

### t10 · C8 回滚运行器 + 核心 FK

- `migrate --rollback-to <version> [--apply]`：`backend/src/main.rs:83-123` 解析参数，`migrate.rs` 默认 `dry_run = !apply`（dry-run 是默认）。✅（CLI 二进制在 Windows 因 printpdf 无法链接，只做编译/库级验证）
- 一次性库演练由本终验真实重跑（§5）：回滚→重放→指纹一致；schema_diff 缺失(block)=0；3 条 FK 的负向对照全部被拒；孤儿预检查 fail-loud 演示成功；111 rollback 误删主键成员列的修复理由（`auth_person_identity` 主键含 `person_id`）被实际 schema 坐实。✅
- squash 基线未做，理由与恢复步骤写入 `docs/work/cross/ops/2026-12-15-002-migration-rollback-and-fk-runbook.md`。✅

---

## 4. 范围核对（inScope / outOfScope）

`git status --porcelain`（163 条）与 `git diff --stat`（108 文件，+550/−45099）逐类归位：

| 区域 | 改动 | 对应任务 | 判定 |
|---|---|---|---|
| `oa4rust/backend/crates/processplatform_assemble_surface/src/**`（40+ 新模块、`dto/`） | 157 条中的主体 | t2 / t8 | inScope ✅ |
| `.../processplatform_assemble_surface/Cargo.toml` | +1 行 testing dev-dep | t2（captain 已扩 inScope） | ✅ |
| `oa4rust/backend/crates/**/Cargo.toml`（62 个）、`shared*/`、`backend/Cargo.toml`、`Cargo.lock` | C7 拆分 | t4 / t9 | inScope（`Cargo.lock` 见 V-6） |
| `oa4rust/backend/scripts/field_inventory_snapshot.py`、`field_inventory.snapshot.json` | 新工具+快照 | t3 / t8 | inScope ✅ |
| `oa4rust/backend/scripts/check_migration_order.py`、`migration_allowlist.json` | 新 lint | t5 | inScope ✅ |
| `oa4rust/backend/crates/shared*/src/migrate.rs`、`backend/src/main.rs`、`migrations/1xx` | 回滚 + FK + 111 修复 | t5 / t10 | inScope ✅ |
| `frontend/packages/sdk/**`、`mobile/**` | C10 | t6 | inScope；desktop、`pnpm-workspace.yaml`、`pnpm-lock.yaml` 零改动 ✅ |
| `laiyipao/server/internal/httpapi/metrics_baseline.go`、`cmd/alertcheck/**`、`deploy/README.md` | C18 | t7 | inScope；`config.go`/`cmd/api`/`service` 零 diff ✅ |
| `docs/work/cross/research/.../10-later-completion-recon.md`、本文件 | 报告 | t1 / t11 | ✅ |
| `.gitignore` | 4 条 negation | captain（t5 inbox 请求，t5 不在其 inScope 未自改） | 团队簿记，非任务越界 |
| `laiyipao/deploy/README.md` 等 | 同上 | t7 | ✅ |

未发现任何任务改到自己的 outOfScope（`desktop`、`pnpm-workspace.yaml`、`pnpm-lock.yaml`、`config.go`、`cmd/api`、`service/`、`shared/src/lib.rs` 除 facade 外均无越界；`shared/src/lib.rs` 是 t9 inScope、t4/t5/t10 outOfScope 的边界，改动来自 t9 的 facade）。

---

## 5. t10 数据库演练复核（真实重跑，不是 SKIP）

方法：自建一次性 `postgres:16-alpine` 容器（loopback、占位口令），不采信报告里的既有容器。

1. **回滚→重放**：`cargo +1.100.1 test -p shared_db rollback_to_target_then_replay_restores_schema -- --nocapture` → `1 passed`。日志显示计划 13 条（120…108 逆序）、逐条事务执行、重放后 schema 全量指纹一致、保留 scratch 库供后续检查。
2. **schema 比对**：`scripts/schema_diff.py --docker <容器> --migrations migrations --versions 111,112` → 44 列；分叉 1（`auth_person_identity.person_id`: declared=TEXT actual=character varying，属登记的类型标签差异）；**缺失（block）= 0**；exit 0。
3. **FK 实际定义**：`fk_auth_person_role_person`（ON DELETE CASCADE）、`fk_x_bbs_user_info_person`（NO ACTION）、`fk_x_bbs_reply_topic`（NO ACTION）均存在且定义正确；孤儿计数 0|0|0。
4. **负向对照**：三条违反 FK 的插入全部被数据库拒绝（含补齐非空列的 `x_bbs_reply`）。
5. **fail-loud 预检查**：事务内删约束并注入 `ghost-person` 后执行 120 的检查块 → `ERROR: refusing FK auth_person_role.person_id -> auth_person.id: 1 orphan row(s), sample: ghost-person`；ROLLBACK 后约束恢复为 1、ghost 行 0。
6. **111 修复理由**：`auth_person_identity` 主键为 `(identity_id, person_id)`，旧 rollback 的 `DROP COLUMN person_id` 会毁主键。

结论：t10 的 DB 证据**真实可复现**，不是 SKIP。演练容器在复核后销毁。

---

## 6. 回退性结论

| 对象 | 结论 |
|---|---|
| **C3 每批** | 实施者声称保留 `snap2..snap7b` 快照，但本机不存在（V-4），**逐批 revert 无法复现**。替代证据：终态是纯搬迁（808 个 fn 多重集一致、router 逐字节相同、测试文件未改），整体 revert 是安全的；单批 revert 需重新生成快照。 |
| **C7 每步** | S1/S2（testing feature + testkit）与 S3/S4（shared_db/shared_http）各自可独立回退：feature 默认关闭、facade 只做 re-export、下游路径不变；实施者做过 S3/S4 revert 演练，本终验以结构与 workspace check 复核，未重跑演练。 |
| **C8 回滚** | `--rollback-to` **默认 dry-run**（`dry_run = !apply`），先校验目标已应用/配对/无重复版本，再逐条事务逆序执行、首个失败即停（不清库）；一次性库演练已真实通过。✅ |

---

## 7. Findings（结构化）

### V-1 · t2 fmt 门禁在最终树为红
- **severity**: medium
- **problem**: t2 的 acceptance 要求每批 `fmt -p 本 crate` 绿。最终树 `cargo +1.100.1 fmt -p processplatform_assemble_surface -- --check` 返回 1，唯一 diff 在 `taskcompleted.rs:1156`：当前是单行 `Ok(Json(ActionResult::legacy_success(Value::Array(data), count, 0)))`，rustfmt 要求拆成多行；HEAD 的同一函数 `taskcompleted_v2_list` 原为多行写法。CI 在 `.github/workflows/oa4rust-ci.yml:97` 跑 `cargo fmt --all -- --check`，该文件会让 CI 失败。
- **requiredFix**: 对该表达式跑 rustfmt（恢复多行写法），并重跑 `cargo fmt -p processplatform_assemble_surface -- --check`。
- **file**: `oa4rust/backend/crates/processplatform_assemble_surface/src/taskcompleted.rs`
- **line**: 1156

### V-2 · DTO 空值语义与 legacy 不一致且无测试守护
- **severity**: medium
- **problem**: legacy 行映射（如 HEAD `u2_taskcompleted_list_row`）对可空列用 `row.get::<_, Option<String>>(...).unwrap_or_default()`，NULL 序列化为 `""`；新 DTO 用 `Option<String>`（`dto/taskcompleted.rs:16-34`、`from_row` 在 `:40`），NULL 序列化为 `null`。`dto_contract` 只断言字段名与 SELECT 别名，不覆盖值语义。前端若对字符串做 `trim()`/拼接会拿到 `null` 而崩溃；即使前端容忍，也是未声明的线上 JSON 变化。
- **requiredFix**: 二选一并记录：① 保留 legacy 语义（`String` + 默认值），或 ② 明确接受 `null` 并补一个值语义测试/前端兼容性证据（在 CI Ubuntu 跑）。
- **file**: `oa4rust/backend/crates/processplatform_assemble_surface/src/dto/taskcompleted.rs`
- **line**: 40

### V-3 · t8 基线计数不准
- **severity**: low
- **problem**: t8 报告称 `ActionResult<Value>` 696→675（−21）。实测 HEAD 为 **699**（`git grep -c` 汇总），当前 675，实际 **−24**。验收「至少减少 20」仍满足，但报告数字不可复算。
- **requiredFix**: 更正报告基线为 699（或说明计数口径），保留实际减少量 24。
- **file**: `docs/work/cross/research/2026-12-14-next-evolution/` 相关交付报告
- **line**: —

### V-4 · C3 每批快照缺失，逐批 revert 不可复现
- **severity**: low
- **problem**: t2 报告称保留 `/tmp/libsplit/snap2..snap7b` 供独立 revert；本机 `/tmp/libsplit`（bash 临时目录与 `D:\tmp` 均查）只有 `head_lib.rs`、`items.json`、`move.py`、`parse.py`、`parse2.py`、`s2_app.txt`、`s2_rows.txt`。终态独立性已由本终验独立证明，但「每批独立回退」这一条只剩文字声明。
- **requiredFix**: 要么重新生成并保存每批快照（含生成脚本与校验和），要么在报告中把该声明降级为「仅终态整体可回退」。
- **file**: `oa4rust/backend/crates/processplatform_assemble_surface/src/`
- **line**: —

### V-5 · t5/t10 的 verify 命令在 C7 拆分后过期
- **severity**: low
- **problem**: 契约里的 `cargo test -p shared migrate` 现返回 `running 0 tests`（migrate 已迁到 `shared_db`）。等价命令 `cargo test -p shared_db migrate` 带 DB 7/7 通过。`crates/shared/src/migrate.rs` 路径同样已不存在。
- **requiredFix**: 更新任务契约/文档中的 verify 命令与路径为 `cargo test -p shared_db migrate`、`crates/shared_db/src/migrate.rs`。
- **file**: `.agent-teams/later-completion/team.json`（只读诊断；由 captain 更新）
- **line**: —

### V-6 · Cargo.lock 被修改，t9 inScope 未列
- **severity**: low
- **problem**: `Cargo.lock` 因新增 workspace 成员被 cargo 自动更新；t9 的 inScope 只列 `shared/`、`shared_db/`、`shared_http/`、`backend/Cargo.toml`。t9 报告已披露，t4 的 inScope 也含 `Cargo.lock`，但按 t9 契约字面仍属范围漂移。
- **requiredFix**: 在团队簿记里登记该文件归 t4/t9 共同所有，或由 captain 明确扩入 t9 inScope。
- **file**: `oa4rust/backend/Cargo.lock`
- **line**: —

### V-7 · 文档完整性门禁为红：solutions 引用了迁移后的旧路径
- **severity**: medium
- **problem**: 本任务契约的 Verify 命令 `node scripts/check-docs-integrity.mjs` 返回 1。`docs/shared/solutions/architecture-patterns/actionresult-9-field-contract.md` 的 frontmatter `module` 写着 `oa4rust/backend/crates/shared/src/response.rs`，该文件在 C7-S4 已迁到 `shared_http/src/response.rs`；文档未同步。HEAD 时该路径存在，因此这是本轮 C7 拆分引入的门禁回退。
- **requiredFix**: 把该文档的 module 路径改为 `oa4rust/backend/crates/shared_http/src/response.rs`（若还引用 `shared/src/error.rs` 等同批迁移文件，一并改正），然后重跑 `node scripts/check-docs-integrity.mjs`。
- **file**: `docs/shared/solutions/architecture-patterns/actionresult-9-field-contract.md`
- **line**: frontmatter `module`

---

## 8. 未复现 / 环境限制（明确不计为通过）

- `dto_contract` Rust 测试与 CLI 二进制级 `--rollback-to`：Windows + printpdf cdylib 链接上限（`export ordinal too large: 7849x`），本机只能编译。DTO 字段契约以独立 Python 复刻验证；回滚 dry-run 以库级测试与代码复核验证。
- `cargo test -p shared migrate`：过期命令，0 个测试；等价命令通过。
- 无数据库时的 migrate 用例 SKIP：本终验自建了一次性库，全部 7 个 migrate 测试都真实运行。
- `cargo test -p processplatform_assemble_surface --lib`：同上链接限制，未宣称通过。
- 前端 desktop、`pnpm-workspace.yaml`、`pnpm-lock.yaml`：不在本期范围，未构建。
- `mcp_server` 的 fmt diff 属既有问题（本次未改这些文件），不计入本轮；但 `shared/`、`shared_http/` 的 fmt diff 来自 C7-S3/S4，应与 V-1 一并修。

---

## 9. 终验结论

- **实质目标**（C3 全量字段吞噬、C7 shared 拆分、C8 数据模型治理、C10 mobile/SDK 拆分、C18 单实例/SLO/CD 准备件）：**可独立复现，达到 Later 清单的交付意图**；数据库演练与 FK 保护是真实、可复现的。
- **门禁状态**：fmt 门禁红（V-1）、文档完整性门禁红（V-7）、DTO 行为差异未守护（V-2），加上 4 条低危证据/范围瑕疵。
- **verdict：`needs_revision`**。修完 V-1（fmt）、V-7（文档旧路径）、V-2（空值语义或补测试）后，其余为报告/簿记修正；之后可重跑本矩阵申请终验通过。

---

## 10. 第二轮终验（t13：t12 修复后复审）

> attempt `23bfedd3-7746-4d21-bab5-c598d2f1bd86`；复审于 2026-12-15 22:31–22:45。
> t12 契约 inScope 5 条路径：`taskcompleted.rs`、`dto/taskcompleted.rs`、`actionresult-9-field-contract.md`、`shared_http/src/response.rs`、`check-docs-integrity.mjs`；登记的 changedPaths 为前 3 个文件。

### 10.1 契约 verify 复跑（全部通过）

| 命令 | exit | 结果 |
|---|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | **0** | 仅既有 manifest unused-dependency 警告 |
| `cargo +1.100.1 clippy -p … --all-targets -- -D warnings` | **0** | 无警告 |
| `cargo +1.100.1 fmt -p … -- --check` | **0** | 无 diff（V-1 已修） |
| `test "$(wc -l < …/src/lib.rs)" -le 800` | **0** | lib.rs **401** 行 |
| `node scripts/check-docs-integrity.mjs` | **0** | 63 份 solutions / 67 个 module 路径 / 51 个正文路径 / 18 条互链，**失效 0**（V-7 已修） |
| `python scripts/field_inventory_snapshot.py --check` | **0** | 计数与第一轮一致（handlers=555 … unparsed=26） |

### 10.2 第一轮 findings 处置

| id | 状态 | 本轮证据 |
|---|---|---|
| V-1 | **已修（closed）** | `fmt -p` exit 0；`taskcompleted.rs:1159` 恢复 rustfmt 多行写法 |
| V-2 | **按原 finding 已修（taskcompleted）** | `dto/taskcompleted.rs` 20 个字段改为 `String`，`from_row` 用 `Option<String>.unwrap_or_default()`；`dto_contract` 未改；crate `check --all-targets` 通过 |
| V-3 | **已更正** | t12 报告记录 HEAD=699、当前 675、实际 −24；与本终验第一轮独立计数一致 |
| V-4 | **声明降级并接受** | 改为「仅终态整体可回退」；本轮重跑 fn 多重集：808 个定义 / 806 唯一，LOST=GAINED=[]，router 与测试文件仍未改 |
| V-5 | **captain 已修** | `docs/work/cross/ops/2026-12-15-002-migration-rollback-and-fk-runbook.md:4` 路径、`:47` 命令已更新（本轮核对）；任务契约 terminal 不再改 |
| V-6 | **captain 已裁定** | `Cargo.lock` 归 t4/t9 共同所有、随 C7 分组提交，不再视为范围漂移 |
| V-7 | **已修（closed）** | 文档内 4 处 `shared/src/response.rs` → `shared_http/src/response.rs`；docs-integrity exit 0 |

范围核对：t12 的 3 个 changedPath 全部落在其 inScope 内；`shared_http/src/response.rs` 与 `check-docs-integrity.mjs` 在 inScope 但核对后无需修改（未改）。当前工作树 `git diff --stat` 为 109 文件 +554/−45103（较第一轮多 1 个文件、+4 行，即 solutions 文档的路径更正）。近 15 分钟内被修改的文件仅为：t12 的 3 个文件、captain 的 runbook、本报告与团队状态文件，无越界。

### 10.3 残留（不阻塞本轮契约，建议跟进）

- **V-2b（medium）**：同类空值语义差异仍在 `dto/task.rs`（23 个 `Option` 字段）与 `dto/read.rs`（17 个 `Option` 字段）：`from_row` 直接 `row.get`，NULL 序列化为 `null`；而 legacy 对应 helper（HEAD `u2_task_list_row` 23 处、`u2_read_list_row` 17 处 `unwrap_or_default`）输出 `""`。t12 的 inScope 只含 taskcompleted，故未修。`read` 的 SELECT 多为 COALESCE/常量，风险集中在 `task` 的 `PP_C_TASK` 裸列与 `read` 的 `xwork` 等少数列。建议：统一为 legacy 语义，或明确接受 `null` 并补值语义测试（CI Ubuntu 跑）；同时与 `dto/mod.rs`「可空列用 Option<T>」的设计口径一并拍板。
- **V-1b（low）**：`cargo fmt --all -- --check` 仍为红：`shared/src/lib.rs:24,34`、`shared_http/src/lib.rs:27`（C7-S3/S4 引入）以及 `mcp_server` 的既有 diff（HEAD 即红，与本轮无关）。t13 契约只要求 surface crate 的 fmt，故不阻塞。
- DTO 契约测试仍无法在本机链接运行（printpdf/MinGW 上限），本轮只做编译验证；字段契约结论沿用第一轮的独立 Python 复刻。

### 10.4 第二轮结论

契约 4 条 verify 全绿；文档完整性门禁绿；C3 终态独立性与路由不变；t12 无越界改动；第一轮 7 条 finding 全部关闭或由 captain 裁定。残留 V-2b（medium）与 V-1b（low）为跟进项，不改变本轮契约结论。

**第二轮 verdict：`pass`**
