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

---

## t297 修正：两条弱 RED、RED① 环境泄漏与超时文案

- 任务：t297（按 t291 验收备注修正）
- 日期：2026-12-23
- 项目：oa4rust
- 写域：oa4rust/backend/crates/shared_testkit/src/testing.rs、oa4rust/backend/README.md、本台账
- 子提交：16aaf2de6（测试与文档）、本文件所在提交（台账）
- 状态：已完成

### 1. 依据

t291 验收备注指出 t276 的测试问题：

1. RED② 只断言返回值：把 `[DB SKIP]` 打印整段删掉仍通过（弱 RED），且未覆盖 OnceLock 只打印一次；
2. RED③ 无库时提前 `return`，在任何实现下都通过（弱 RED）；
3. `DB_PROBE_TIMEOUT_SECS` 的超时文案硬编码「2s」，与实际配置不符；
4. backend/README 的 t276 节写「可见哪些用例被跳过」，与实现不一致
   （默认 SKIP 只打印一次原因与检查方式，不逐条列用例）。

### 2. 改动

- RED②（`db_skip_is_visible_without_secret`）：同进程无法捕获 `eprintln!`，改为父用例拉起本测试
  二进制的子进程（过滤器 `db_skip_notice_child`，`--nocapture`），断言子进程 stderr 中
  `[DB SKIP]` **恰好一次**（覆盖 OnceLock）且不含口令 t297-sentinel-secret。新增子进程臂
  `db_skip_notice_child`（仅当 `OA4RUST_DB_SKIP_CHILD` 设置时执行，两次探测不可达库）。
- RED③（`db_available_passes_without_required`）：无库时不再提前 return，改为在探测线程中要求
  `DB_REQUIRED=1` 必须 panic（`join()` 必须为 Err）；有库时断言无 required 为 true 且
  required 模式下不误 panic。
- RED①（保留用例与断言，修环境泄漏）：原 `#[should_panic]` 在 panic 后不执行清理，
  `DB_REQUIRED=1` 与不可达 `DATABASE_URL` 永久残留，让并发的不加锁用例随机 panic
  （实测 `is_unique_violation_…`/`upsert_…` 失败）。改为线程内捕获 panic、先恢复环境，
  再断言 panic 信息含 `[DB REQUIRED]` 且不含口令。
- 四个原本不加锁的真库用例（upsert×2、is_unique_violation、control_client）加 `ENV_LOCK`
  串行化，消除与上述用例的环境竞态。
- 超时文案：新增 `probe_timeout_message(secs)`，`is_db_available` 的超时分支使用本次实际
  配置值（不再硬编码 2s）。
- README：措辞改为「只给原因与检查方式，不逐条列用例；默认被 libtest 捕获，
  `cargo test -- --nocapture` 可见」。
- 顺带修 `testing.rs` 既有 lint：doc 列表空行、`and_then(|u| Some(..))` → `map`，并 rustfmt。

### 3. 验证

- 超时文案 RED：先 `cargo test -p shared_testkit --lib` 编译失败 `E0425: cannot find
  function probe_timeout_message`；实现后该用例通过。
- RED② 变异验证（临时破坏实现，验证后恢复）：
  - 删除 SKIP 打印 → 断言失败 `left: 0, right: 1`；
  - 去掉 OnceLock 去重（每次打印）→ 断言失败 `left: 2, right: 1`。
- RED③ 变异验证：去掉无库分支的 `DB_REQUIRED=1` → 断言失败
  「无库且 DB_REQUIRED=1 时必须 panic（fail loud）」，恢复后通过。
- 全量（真实计数）：`cargo test -p shared_testkit --lib` 连续 3 次均为
  **20 passed / 0 failed / 0 ignored**。
- `cargo clippy -p shared_testkit --all-targets --no-deps -- -D warnings`：通过；
  `rustfmt --check`（仅 testing.rs）：通过。

### 4. 结果

- RED② 在日志缺失或重复打印时都会变红；RED③ 在强制模式未 panic 时变红；
  RED① 不再泄漏进程级环境变量；超时文案与配置一致；README 与实现一致。
- 测试数 18 → 20（RED② 拆成父/子进程两臂，新增超时文案用例）。

### 5. 遗留风险

1. RED② 依赖「127.0.0.1:1 不可达」与 libtest 的过滤器名 `db_skip_notice_child`；
   若该测试二进制改为 `harness = false` 需同步调整。
2. 有库分支（RED③ 的 true 路径）本地无库未覆盖，只在 CI 真库环境覆盖。
3. 子进程方案每轮多花约 1–2s。
4. `ENV_LOCK` 只覆盖显式取锁的用例；将来新增 `is_db_available` 调用方仍需取锁。

---

## t358 补记：testing.rs rustfmt 门禁修复

- 追加提交 `6e690a644`（不改写 16aaf2de6）：按 `rustfmt --edition 2024` 修复 testing.rs 三处格式（dbname 折叠单行、`{header, Request}` → `{Request, header}` ×2），功能逻辑零改。
- 验证：`rustfmt --check` exit 0；`cargo clippy -p shared_testkit --all-targets --no-deps -- -D warnings` exit 0；`cargo test -p shared_testkit --lib` 20 passed / 0 failed / 0 ignored。
- 五段式台账见 oa4rust/docs/ops/2026-12-23-oa4rust-t358-rustfmt-fix.md。
