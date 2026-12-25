# t596 file 附件/目录列表 7 个读口 Session 与属主门控

## 元数据（6 项）

- 任务: t596（attempt 1，修 t590-C3）
- 日期: 2026-12-24
- 状态: PASS（真库 RED→GREEN + 变异可区分 + lib 137/0/29 + cargo check --tests 通过）
- 范围: 仅 `oa4rust/backend/crates/file_assemble_control/` 与本台账
- 提交: 追加提交（不改写历史提交）
- 关联: t590 只读调研 C3、t585 候选 2

## 依据

t590 报告（HEAD `0546ca26c`）：`oa4rust/backend/crates/file_assemble_control/src/lib.rs`
7 个列表读口无 Session、无属主过滤，任意登录用户可按 top/folder/filter_name/complex
枚举他人文件名、person 属主与目录元数据；其中 `attachment2_list_filter_name`
的 `name ILIKE` 可跨用户全局搜索文件名。路由
`oa4rust/backend/crates/file_assemble_control/src/routes.rs:131-132,139-141,149-150`
与 `:200,202,214-217,230-231` 为根路径与 `/file/...` 双别名，均可达。
同 crate 已收口的 `attachment_list_editor_owner`（`lib.rs:880-908`）与
`attachment2_list_editor_owner`（`lib.rs:1389`）提供既有口径：
`require_session` + 非 admin `WHERE person = $N`。本次仅新增缺失门，不改已收口路径。

## 改动

- `oa4rust/backend/crates/file_assemble_control/src/lib.rs`：
  7 个 handler 全部补 `session: Option<Extension<shared::session::Session>>`、
  `require_session(session)?` 与 `shared::middleware::is_admin(&pool, &session.person_unique)`，
  SQL 追加 `AND (person = $N OR $M::boolean)`（非 admin 仅本人，admin 放行）：
  - `attachment_list_folder_folderId`（`:912`）、`attachment_list_top`（`:970`）
  - `attachment2_list_filter_name`（`:1417`）、`attachment2_list_folder_folderId`（`:1445`）
  - `attachment2_list_top`（`:1501`）、`complex_folder_id`（`:2171`）、`complex_top`（`:2189`）
- `oa4rust/backend/crates/file_assemble_control/src/tests.rs:896,1071`：
  两个既有 `#[ignore]` 直接调用补 `Some(Extension(shared::testing::test_session(...)))` 签名实参。
- `oa4rust/backend/crates/file_assemble_control/tests/t596_attachment_list_gate_contract.rs`（新增）：
  真库契约覆盖 7 个 handler × 2 组路由别名共 14 条，逐条断言匿名 401、
  B 读不到 A canary/属主/id、B 可读自身 canary、A/admin 200 且可读 A canary。

## 验证

- RED（修复前，真库 `DB_REQUIRED=1`）：契约失败
  `assertion left == right failed: 匿名不得读取 GET /attachment/list/top left: 200 right: 401`。
- GREEN（修复后）：契约 `1 passed; 0 failed; 0 ignored`；
  `cargo test -p file_assemble_control --lib` 基线 `137 passed; 0 failed; 29 ignored`（与修复前一致，零回归）。
- 变异可区分：临时移除 `attachment_list_top` 的 `AND (person = $1 OR $2::boolean)` 与参数绑定，
  契约失败于 `B 不得在 GET /attachment/list/top 读到 A 的 canary`，随后已恢复。
- `cd oa4rust && cargo check --tests`（实际工作区根 `oa4rust/backend`）：`Finished dev profile`，0 error。
- 测试库使用本地占位连接 `postgres://<user>:password@<host>:<port>/<db>`，
  未将真实地址、端口或凭据写入仓库。

## 结果

7 个读口（14 条路由别名）全部具备 Session 门与非 admin person 归属过滤，
`filter_name` 不再跨用户搜索；匿名 401、B 不含 A 数据、A/admin 200。
既有 `*_editor_owner` 两处未改；提交只含 file crate 与本台账。

## 遗留风险

- 无会话的直接 handler 调用点（如 `tests.rs` 已忽略用例）须持续随签名更新；
  未来新增 `attachment*/complex*` 列表读口应复用同一 `require_session` + `is_admin` + `person` 口径。
- 本次只收口元数据列表，附件二进制下载与 share 下载门控由其他任务分别治理；
  非 admin 仅可见 `person` 等于其 `person_unique` 的行，历史数据中 `person` 为空的旧行仅 admin 可见。
