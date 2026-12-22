# t102 收件箱 keyset 游标硬删边界 + 全 workspace 带库测试基线

## 现象与根因
- `/message/assemble/communicate/message/inbox/paging` 的 keyset 游标是裸消息 `id`（`INBOX_KEYSET` 排序 `COALESCE(m.create_time,'') DESC, COALESCE(m.id,'') DESC`）。游标行被硬删后 `SELECT ... WHERE m.id=$1` 无法解析出 `create_time`，旧行为回退 offset 或空页，造成新消息插入时跳条/空页。
- 移动端 `oa4rust/mobile/src/pages/message/message.vue` 同样把 `id` 当 keyset 游标，需要先查锚点行；锚点行不存在时退化为 offset。

## 设计（保留旧 offset 与旧 id 游标兼容）
- 后端 `oa4rust/backend/crates/message_assemble_communicate/src/lib.rs`：新增 `INBOX_CURSOR_PREFIX = "c1_"` 与复合游标 `encode_inbox_cursor` / `decode_inbox_cursor`（`c1_` + base64url(`create_time\0id`)，严格长度/字符集校验，非法返回 400）。分页 SQL 用 `((COALESCE(m.create_time,''), COALESCE(m.id,'')) < ($3::text, $4::text))` 与 `INBOX_KEYSET.order_by(false)` 完全对齐；旧裸 `id` 游标仍通过查锚点行解析，查不到时维持 t96 既有 200 空页语义，不支持的游标仍走 offset。
- 移动端 `oa4rust/mobile/src/utils/inboxCursor.ts` + `message.vue`：纯 TS UTF-8/base64url 编解码（不依赖 uni-app 缺失的 btoa/atob），`inboxCursorOf(row)` 输出 `c1_` 复合游标，`message.cursor.test.ts` 的 keyset 续页改为直接解游标，不再依赖锚点行；旧裸 id 游标与 offset 路径保留。

## 验证（RED→GREEN）
- 后端定向测试 `oa4rust/backend/crates/message_assemble_communicate/src/tests_u2.rs`：`t102_inbox_cursor_survives_hard_delete_of_cursor_row`、`t102_inbox_cursor_codec_and_ordering_consistency`；先 RED 后 GREEN，`2 passed; 0 failed`（95 filtered out）。
- 移动端 `message.cursor.test.ts` RED 2 failed → GREEN 6 passed，`message.pagination.test.ts` 回归修复；`pnpm --dir oa4rust/mobile test` 144 files / 1016 tests passed；`pnpm --dir oa4rust/mobile typecheck` passed。
- 全 workspace 带库测试（容器 `oa4rust-t115-rust`，独立 scratch DB `oa4rust_t102`，`DATABASE_URL=postgres://postgres:postgres@172.17.0.7:5432/oa4rust_t102`，`CARGO_TARGET_DIR=target-linux`，`cargo test --workspace --no-fail-fast`）：234 test binaries，7295 passed / 4 failed / 299 ignored。

## 4 条基线失败（均与本改动无关，已定位到既有提交）
1. `general_assemble_control/tests/r594_worktime_weekday_contract.rs:192` 与 `r595_forwarddays_days_contract.rs:177`：源码字面量守卫期望 4 处 `let weekday = worktime_fallback_weekday(&date);`，实际 0 处；因 `4bfe58d8c`（WorktimeFlagRow 收敛重构）删除字面量，与 t88/t134 源码断言清单同类陈旧断言。
2. `jpush_core_entity/tests/r616a_jpush_device_delete_owner_contract.rs:161`：源码守卫期望 2 处 `let sess = require_session(session)?;`，实际 3 处；同属 t939/t948 收敛后的陈旧源码断言。
3. `oa4rust/tests/idor_matrix.rs:1525` `seeded_route_scan_handler500_ratchet`：种子化 `x_automation_rule` 违反 `x_automation_rule_action_type_chk`（由 `ab0c810ff` t974 引入），种子生成器未随约束更新。

## 遗留风险
- 独立复核者若在 Windows 新建 target 链接 `printpdf v0.13.1` cdylib 会撞 mingw ld `export ordinal too large: 78491`；本轮验证在 Linux 容器 `oa4rust-t115-rust` 使用共享 `CARGO_TARGET_DIR=target-linux` 完成，无 RUSTFLAGS/linker 覆盖。
- 复合游标前缀 `c1_` 对旧客户端为未知格式，旧客户端会按 offset 回退；新旧客户端混跑时分页不会跳条（旧 offset 分支仍保持兼容）。

## t115 收口（rustfmt）
- t103 复核唯一 finding F1（low）：`message_assemble_communicate/src/lib.rs:59` 与 `src/tests_u2.rs` 未过 rustfmt。
- 仅对这两文件执行 `rustfmt --edition 2024`（与 backend `edition = "2024"` 一致），无逻辑改动；`cargo fmt -- --check` 全后端干净（FMT_EXIT=0）。
- 定向带库复跑 `cargo test -p message_assemble_communicate t102_inbox_cursor`：2 passed / 0 failed（95 filtered out）。
