# oa4rust DB 静默跳过治理与 CI 强制真库（t276 / t288 台账补写）

- 任务：t276（DB 静默跳过治理）、t288（t276 新增步骤的 YAML 缩进修复）、t296（本台账补写）
- 日期：2026-12-23
- 项目：oa4rust
- 写域：oa4rust/backend/crates/shared_testkit/src/testing.rs、oa4rust/backend/README.md、.github/workflows/oa4rust-ci.yml（CI 文件由 t276/t288 授权跨出 oa4rust/）；本台账 oa4rust/docs/ops/2026-12-23-db-required-ci.md
- 子提交：8e424f903（t276 实现）、b9304b93c（t288 缩进修复）、本文件所在提交（t296 台账）
- 状态：已完成（t276/t288 已提交；本台账为事后补写）

## 1. 依据

- 问题：全仓约 408 处测试以 `if !is_db_available().await { return; }` 守卫真库依赖；无库时直接
  `return`，`cargo test` 摘要不区分「跑过」与「跳过」→ 静默全绿（假绿）。
- 治理口径（t276）：
  - `DB_REQUIRED=1` 强制真库：库不可用时 `is_db_available` panic（fail loud），不再假绿；
  - 默认（无 `DB_REQUIRED`）：无库时打印一次 `[DB SKIP]`（含原因与检查方式，不含凭据），保持跳过不失败；
  - `DB_PROBE_TIMEOUT_SECS` 可调探活窗口（默认 2s）；
  - CI 三个真库步骤设 `DB_REQUIRED=1`。
- 关联：t298 复核确认工作流可解析（13 jobs）且 `DB_REQUIRED=1` 恰好 3 处。

## 2. 改动

- 8e424f903 `feat(oa4rust): t276 DB silent-skip governance (DB_REQUIRED + visible SKIP)`：3 文件，+173/−16。
  - `oa4rust/backend/crates/shared_testkit/src/testing.rs`：
    - `is_db_available` 改为 match 探活结果；失败时若 `DB_REQUIRED` 为 `1` 或 `true`（大小写不敏感）
      则先打印 SKIP 行再 panic，报错只回显脱敏的 `user@host:port/db`，绝不回显口令；
    - 默认路径经进程级 `OnceLock` 只打印一次 `[DB SKIP]` 并返回 false（每个测试二进制一次，不刷屏）；
    - 新增 `db_probe_timeout_secs()` 读取 `DB_PROBE_TIMEOUT_SECS`（默认 2）；
    - 原 `is_db_available_returns_bool_without_panicking` 替换为三条用例（见 §3）。
  - `oa4rust/backend/README.md`：新增「数据库可见跳过与强制真库（t276）」一节（可见 SKIP、
    DB_REQUIRED、探活窗口、本地起库与迁移步骤）。
  - `.github/workflows/oa4rust-ci.yml`：unit-tests 与 integration-tests 的 parity / integration
    三个步骤加 `DB_REQUIRED: "1"` 与说明注释。
- b9304b93c `ci(oa4rust): 修正 t276 新增步骤的 YAML 缩进，工作流可解析 (t288)`：
  `oa4rust-ci.yml` 1 文件 +15/−15，纯缩进修复（`git diff -w` 为空），让 8e424f903 引入的块可被 YAML 解析。

## 3. 验证

- `cargo test -p shared_testkit --lib`：18 passed / 0 failed / 0 ignored（本次复核实跑）。
- 三条 RED（先红后绿，用例名）：
  - `db_required_makes_unavailable_db_fail`：`DB_REQUIRED=1` 且库不可达 → `should_panic(expected = "DB REQUIRED")`；
  - `db_skip_is_visible_without_secret`：默认无库 → 返回 false、只打印一次 SKIP、日志不含口令；
  - `db_available_passes_without_required`：库可达 → 返回 true（无库时保持可见跳过不 fail）。
  RED 证据来自 t276 执行报告与 8e424f903 提交信息；本次复核只重跑 GREEN，未重放 RED。
- `python -c "yaml.safe_load(...)"` 解析 `oa4rust-ci.yml`：通过，13 个 jobs（本次复核实跑）。

## 4. 结果

- shared_testkit 18/18 通过；工作流可解析（13 jobs）；`DB_REQUIRED: "1"` 实际出现 3 处
  （unit-tests 1 处、integration-tests 2 处）。
- 默认无库行为从「静默跳过」变为「一次可见 `[DB SKIP]` + 跳过」；CI 真库 job 从「可能假绿」
  变为「库不可用即失败」。

## 5. 遗留风险

1. CI 工作流无法在本地真跑：YAML 解析与静态核对不能替代 GitHub Actions 的实际执行。
2. 无库开发者需要真库时必须自行设置 `DATABASE_URL`（文档已给步骤），否则相关用例仍跳过。
3. 探活超时默认 2s：冷启动较慢的数据库可能被误判不可用（可用 `DB_PROBE_TIMEOUT_SECS` 调大）。
4. 无库时本族用例仍是「跳过而不失败」：可见性不等于强制，未设 `DB_REQUIRED=1` 的环境仍可能漏跑。
