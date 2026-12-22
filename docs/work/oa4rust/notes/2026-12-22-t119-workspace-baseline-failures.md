# t119 — 全 workspace 4 条既有失败基线收口

基线：t102/t103 全后端带库 `cargo test --workspace --no-fail-fast`（容器 `oa4rust-t115-rust`，隔离库 `oa4rust_t102`，`CARGO_TARGET_DIR=target-linux`，工具链 1.100.1）234 binaries / 7295 passed / 4 failed / 299 ignored。逐条定位根因并收口，不跳过、不削弱既有断言，未改 t96/t102 游标逻辑。

## 1. r594:192 与 r595:177（测试陈旧，非业务缺陷）
- **红证据**（修前直跑）：
  - `r594_worktime_weekday_contract.rs:192` `assertion left == right failed: 四端点均用 helper; left: 0, right: 4`
  - `r595_forwarddays_days_contract.rs:177` `assertion left == right failed: R594 四端点调用零回归; left: 0, right: 4`
- **根因**：`4bfe58d8c`（WorktimeFlagRow 收敛重构）将五个 `worktime_*_date` 端点原本各自内联的星期回退逻辑抽到 `crates/general_assemble_control/src/dto/worktime_flag_row.rs:75-95` 的 `WorktimeFlagRow::fallback`，`src/lib.rs:2726/2753/2780/2807/2834` 各调用 1 次（共 5 次）。语义逐分支保留：`let weekday = crate::worktime_fallback_weekday(&date);`、`weekday.map(|w| w >= 5).unwrap_or(false)`、`indefined: weekday.is_none()`；`src/lib.rs:2692` helper 仍只定义一次、`total_days` 仍为 0。两条契约仍在断言 `src/lib.rs` 中 4 处旧内联字面量，故必红。
- **修复**：按现行 DTO 语义更新断言：`lib.rs` 中 5 次 `WorktimeFlagRow::fallback(` + helper 定义 1 次 + `total_days` 0 次；`dto/worktime_flag_row.rs` 中 helper 调用 1 次 + 周末/indefined 语义字面量各 1 处。其余行为与 SQL 断言未动。
- **注入反证**：临时把 DTO 中 `w >= 5` 改为 `w >= 6`，r594 两条用例与 r595 守卫用例全部精确变红；还原后字节一致并复绿。
- **提交**：`11595f90f`（r594）、`bde220c28`（r595）。

## 2. jpush r616a:161（测试陈旧，安全语义增强）
- **红证据**（修前）：`r616a_jpush_device_delete_owner_contract.rs:161` `assertion left == right failed: device_get + device_delete must keep session value; left: 3, right: 2`。
- **根因**：`src/lib.rs:98` R626a 给 `device_list` 增加 owner 归属校验（`DEVICE_LIST_OWNER_PREDICATE`），也使用 `let sess = require_session(session)?;`；加上 `device_get:154`、`device_delete:315`，现共 3 处。R616a 断言写于 R626a 之前，故计数滞后；非越权或绕过——`device_create:193` 仍是无会话值的 `require_session(session)?;`，与测试注释一致。
- **修复**：断言 3 处并补 `DEVICE_LIST_OWNER_PREDICATE` 存在性守卫；`device_delete` 函数体与 `device_read_allowed` 次数 2 的既有断言未动。
- **注入反证**：临时把 `device_list` 处字面量改为 `let sess = { let s = require_session(session)?; s };`（编译通过但去掉精确字面量），测试 `left: 2, right: 3` 精确变红；还原后字节一致并复绿。
- **提交**：`46d0ae1d8`。

## 3. idor_matrix 种子违反既有 CHECK（种子违规，非业务缺陷）
- **红证据**（修前）：`[种子失败] x_automation_rule: new row for relation "x_automation_rule" violates check constraint "x_automation_rule_action_type_chk" (SQLSTATE 23514)`，`tests/idor_matrix.rs:1525` `种子化失败表 1 张`。
- **根因**：迁移 `126_automation_rule.sql:14`（t974 / `ab0c810ff`）定义 `CONSTRAINT x_automation_rule_action_type_chk CHECK (action_type IN ('webhook', 'message'))`；`seed_literal` 对普通文本列生成通用 `'seed'`，未随新约束更新 `constrained_text` 白名单（此前已有 `init_server_command.command`、`x_query_neural_job.action` 两项）。导致全表种子器对 `x_automation_rule` 插不进 1 行，该表读路径不被覆盖。
- **修复**：`constrained_text` 增加 `("x_automation_rule", "action_type") => Some("'webhook'")` 并注明迁移 126 约束依据；不关闭约束、不跳过失败。
- **绿证据**：`seeded_route_scan_handler500_ratchet` 1 passed，扫描覆盖 读 1551 / 写 1383（共 2934），401 比例 0.2%，无种子失败。
- **提交**：`f594b3891`。

## 验证命令与结果
- 修复前基线 RED：`cargo test -p general_assemble_control --test r594_worktime_weekday_contract --test r595_forwarddays_days_contract -p jpush_core_entity --test r616a_jpush_device_delete_owner_contract --no-fail-fast` → 3 targets failed（错误见上）；`cargo test --test idor_matrix seeded_route_scan_handler500_ratchet` → 1 failed（23514）。
- 修复后定向 GREEN：同上三条契约 `2 passed / 3 passed / 2 passed`，`seeded_route_scan_handler500_ratchet` `1 passed`。
- 格式：`rustfmt --edition 2024` 仅对本人 4 个测试文件执行，`cargo fmt -- --check` 全后端 FMT_OK（exit 0）。
- 全 workspace 回归 GREEN：`cargo test --workspace --no-fail-fast`（同容器/隔离库/工具链）240 个 test result 行，**7299 passed / 0 failed / 299 ignored**，无 `error: test failed`；基线 7295 passed / 4 failed / 299 ignored 的 4 条失败全部收口，且无新增失败。
- 约束核对：未修改 t96/t102 游标逻辑；未改任何生产业务代码；未削弱既有断言；未 push 远端。
