# t249：r656d MCP 身份派发守卫强化（抗注释/重绑定/decoy 绕过）

- 元数据补录（t267）：任务 t249 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（:3） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

日期：2026-12-23 · 任务：t249（依据 t247 的绕过反证）

## 背景

t247 复核发现 r656d 的按行字符串匹配可被 3 个可编译变异绕过：

- M1c：`main.rs` 把 `Some(session)` 改成 `None // Some(session)`，注释里保留 anchor；
- M3：`tool_bridge.rs` 在派发前 `let session = session.and(None::<Session>);` 静默丢弃身份；
- M4：删除真正的 `req_builder.extension(session)`，只留一行注释 decoy。

## 改动

1. `oa4rust/backend/tests/r656d_mcp_session_dispatch_contract.rs` 重写为 AST 守卫（syn 解析，
   注释与字符串天然不参与匹配）：
   - ① 派发点唯一，第二参数必须恰为 `Some(session)`；
   - ② 在 `call_tool_with_session` 函数体内禁止任何名为 session 的 `let` 重绑定、赋值，
     以及任何对 session 的方法调用（如 `and` / `map` / `take`）；
   - ③ `req_builder.extension(...)` 必须恰好一次、参数必须是 session，且必须位于
     `if let Some(session) = session` 的 then 分支内（AST 包含关系，强于花括号级）；
   - ④ `call_tool`（stdio/API-key）必须恰好一次 `call_tool_with_session(..., None)`；
   - ⑤ 变异反证：注释 decoy 不影响正常判定；真派发换成无参调用 + 注释 anchor 必须红；
     M1c、M2c、M3、M4 四个变异全部必须红。
2. `oa4rust/backend/Cargo.toml`：新增 dev-dependency `syn = { version = "2", features = ["full", "visit"] }`
   （仅测试使用；Cargo.lock 同步依赖边）。
3. `oa4rust/backend/src/main.rs`：`mcp_guard_tests::mcp_tools_call_requires_admin_before_dispatch`
   增加无会话请求臂（401 且不派发），补齐 ⑤ 的 `/mcp` 运行时用例（无数据库依赖，沿用 mock_pool）。

## 验证

- `cargo test --offline --test r656d_mcp_session_dispatch_contract`：6 passed / 0 failed
  （含 M1c/M2c/M3/M4 变异反证与注释 decoy 反证）。
- `cargo test --offline --bin oa4rust mcp_guard_tests`：4 passed / 0 failed。
- `cargo clippy --offline --bin oa4rust --test r656d_mcp_session_dispatch_contract -- -D warnings`：通过。
- `rustfmt --edition 2024 --check src/main.rs tests/r656d_mcp_session_dispatch_contract.rs`：通过。

## 结果

r656d 不再依赖按行字符串窗口：注释、重绑定、注释 decoy 三类绕过都被 AST 断言覆盖并各有变异反证；
运行期 `/mcp` 用例补充无会话 401 臂。未改业务逻辑。

## 遗留风险

- 守卫按 AST 形状锁定实现细节；未来若把 Session 注入方式改为中间件（而非 `req_builder.extension`），
  需要同步更新守卫与台账理由，而不是放宽断言。
- 运行期 admin 放行路径依赖真实数据库（is_admin），无库只能验证拒绝分支。
