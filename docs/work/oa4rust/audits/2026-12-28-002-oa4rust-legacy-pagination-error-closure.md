# oa4rust legacy_success / SKIPPED 活端点闭环审计（2026-12-28-002）

依据：`docs/work/oa4rust/audits/2026-12-28-001-oa4rust-live-endpoint-inventory-audit.md`（t5 活端点清单）。
本轮遵循「不机械全量替换、不伪造端点」原则，只闭环 LIVE 高风险面并建立可回归契约。

## 1. 页长冒充总数（LIVE 唯一站点）

- 修复：`oa4rust/backend/crates/attendance_assemble_control/src/lib.rs:1789-1822`
  `attendancedetail_mobile_filter_list_page_page_count_count`
  （`GET/PUT /attendance/assemble/control/attendancedetail/mobile/filter/list/page/{page}/count/{count}`）。
- 旧行为：`let count = data.len() as i64;`，`size` 恒为 `0`；移动端分页器把本页条数当作总条数，翻页提前终止。
- 新行为：同一 `WHERE ($1::text IS NULL OR person_id = $1::text)`、同一 `detail_person_scope` 权限作用域下独立 `SELECT COUNT(*) AS c`，`legacy_success(data, total, size)` 返回真总数与实际页长；`COUNT` 与列表查询共用 `where_sql`，避免谓词漂移。
- 契约测试：`oa4rust/backend/crates/attendance_assemble_control/tests/mobile_filter_pagination_contract.rs`（scratch 库全量迁移 + 真库执行）：
  - 普通用户第 1 页 2 条、`count=3`、`size=2`；第 2 页 1 条、`count` 仍为 3；第 5 页空数据但 `count` 仍为 3（回归页长冒充总数在越界页会变成 0）。
  - 普通用户只见本人 3 条，管理员见全公司 15 条且两页无重叠，验证权限作用域与 COUNT 一致。
  - 非法 `page/size` → HTTP 400 + `type:error` 且带真实业务 `message`；缺 Session → HTTP 401 + `type:error`，不得 HTTP 200 + `type:error` 假成功。

## 2. HTTP 200 + type:error 假成功策略与验证

- 真库契约已在上条覆盖非法分页参数与未认证失败必须返回 400/401，而非 200 包装 `ActionResult::error`。
- 前端消费侧（本轮核对，未重复改动）：
  - 桌面 `oa4rust/frontend/packages/apis/src/domainFacades.ts` 的 `guardEnvelope` + `domainFacades.error-envelope.test.ts` 已对 2xx `type=error` 抛 `ApiError` 并透传真实 `message`；
  - 移动端 `oa4rust/mobile/src/services/http.ts:76-79` 的 `parseEnvelope` 已对 2xx `type=error` 调 `extractErrorMessage` 并抛 `ApiError`。
- 剩余 LIVE 风险面：t5 统计 92 条 LIVE 路由 × 159 处 `Ok(Json(ActionResult::error(...)))` 站点，其中多为 legacy "xxx not found" 语义。统一机械改成 `Err(AppError)` 会改变历史响应契约，故本轮不做全量替换；后续按端点逐个确认前端依赖后迁移，优先级见 t5 审计 §8 P0-2。配置族 `POST /config` 空 `configs` 的 200+error 由 file_assemble_control owner 随 t6 处理。

## 3. SKIPPED 归类与行为化

- t5 重测确认 `772` 条 `// SKIPPED:` 全部在 `66` 个 `tests_generated.rs`：522 条 `requires Session parameter`、213 条 `not accessible`、30 条 `requires tower`、7 条 `has unresolvable params`；属**生成式测试占位**，非生产 501 缺口。cms `lib.rs:5654` 的 1 条遗留注释对应已真实实现的 `form_formFlag_appinfo_appFlag`。
- 本轮对其中「Session 参数导致跳过」的 LIVE 高优先级端点 `attendancedetail_mobile_filter_list_page_page_count_count` 用 `shared::testing::test_session` 建立真库行为契约（§1），以行为化替代占位；其余 35 处 OpenAPI-only 页长冒充与生成式 SKIPPED 不批量改写，留待按 owner 分批处理。

## 4. 验证证据

- `cargo check --workspace --tests`：通过（exit 0）。
- `cargo test -p attendance_assemble_control --lib`：249 passed / 0 failed / 15 ignored。
- `cargo test -p attendance_assemble_control --test mobile_filter_pagination_contract`（真库 `DATABASE_URL` 指向本地 scratch PostgreSQL）：1 passed / 0 failed（真库执行，非跳过）。
- 无数据库时该契约测试按仓库约定输出 `ATTENDANCE_MOBILE_PAGE_SKIP` 并不失败；真库验收须设 `DATABASE_URL` 或 `DB_REQUIRED=1`。

## 5. 变更文件

- `oa4rust/backend/crates/attendance_assemble_control/src/lib.rs`
- `oa4rust/backend/crates/attendance_assemble_control/tests/mobile_filter_pagination_contract.rs`
- `docs/work/oa4rust/audits/2026-12-28-002-oa4rust-legacy-pagination-error-closure.md`
