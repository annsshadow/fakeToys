# t439 /commend/list paging 两读口会话与可读文档门

- 任务：t439
- attempt：c7016558-7ca5-4dcb-bfaf-ef44fc757b81
- 成员：oa-owner-2
- 日期：2026-12-23
- 范围：oa4rust/backend/crates/cms_assemble_control
- 提交：75fbc6c3e（代码+测试）；本文档单独提交
- 行号复钉（2026-12-24，t540）：t521 之后 t509/t522/t523/t524 等继续改动 `lib.rs`，下列 `lib.rs` 行号已按当前 HEAD 复核更新（`routes.rs:467/240` 未变，仍指向两个路由注册行）。

## ① 依据/问题

- t436 只读发现两个推荐列表读口对匿名返回全表 `x_cms_commend`（id、doc_id、person_id、create_time），与 IDOR-P2-14 同类：
  - `POST /commend/list/paging/{page}/size/{size}`（`routes.rs:467` → `lib.rs:2095`）调用 `list_from_table_filtered_legacy(&pool, "x_cms_commend", "deleted_at IS NULL", &[])`，无 Session、无行过滤。
  - `GET /commend/list/paging/{docId}`（`routes.rs:240` → `lib.rs:8024`）以查询参数 `doc_id` 查 `x_cms_commend`，无 Session、无文档读权限校验。
- 前端调用方核对：`oa4rust/frontend/packages/apis/src/index.ts:568-570` 中 `commendApi` 仅有 `detail` 与 `request` 基址；全前端无 `/commend/list/paging` 生产调用，仅 dist 中 `commendApi.list: () => api.get('/commend/list')`（非 paging 两口）。故补门不影响现有前端调用。

## ② 根因

- 两个 handler 签名均未提取 `Option<Extension<Session>>`，也没有接入同文件已存在的可读文档/评论口径。
- 推荐表 `x_cms_commend` 无 `status` 列，可见性须由所属文档 `x_cms_data_document`（published / creator / author_id）或本人推荐、管理员身份推导；这与 `CMS_COMMENT_LIST_VISIBLE_SQL`（`lib.rs:8522`）一致。

## ③ 改动

- `cms_assemble_control/src/lib.rs`：
  - 新增 `CMS_COMMEND_LIST_VISIBLE_SQL`（`lib.rs:8531`），与 `CMS_COMMENT_LIST_VISIBLE_SQL` 同口径（本人推荐 / 可读文档 / 管理员），参数 `$1` 会话人、`$2` 是否管理员。
  - `commend_list_paging_page_size_size`：接 `Option<Extension<Session>>`，`require_session` + `is_admin` 后以 `CMS_COMMEND_LIST_VISIBLE_SQL` 过滤。
  - `commend_list_paging`：接 `Option<Extension<Session>>`，`require_session` 后经 `cms_gate_document_read`（NotFound→404、Forbidden→403）再分页查询。
- `cms_assemble_control/src/security_gate_tests_read_a_b1.rs`：新增 `b1_cms_commend_lists_are_scoped` 及 `commend_paging` / `commend_by_doc` helper。夹具：A 私有草稿 + 推荐、B 私有草稿 + 推荐、A 已发布文档 + B 推荐；断言匿名两口 401、B paging 不见 A 草稿推荐且按 A 草稿查询 403、B 看得到自己推荐与已发布文档推荐、A 看得到自己草稿推荐；末尾清理。
- `cms_assemble_control/tests/nullable_create_time.rs`：适配 `commend_list_paging` 新签名，补 `x_cms_data_document` 夹具并以 `test_session("p1")` 调用，保持 NULL create_time 解码契约。

## ④ 验证

环境：宿主 `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings`；真库测试在 `rust:1.100-bookworm`（固定工具链 1.100.1、离线）＋本任务创建的 PG16 容器中执行，131 条正向迁移按 `migrate.rs` 发现规则以 psql 应用。

- `cargo fmt --check -p cms_assemble_control`：PASS（宿主）。
- `cargo clippy -p cms_assemble_control --all-targets -- -D warnings`：PASS（宿主）。
- RED（独立容器以去门 RO 覆盖 `lib.rs`，保留新签名）：新测试 FAILED，匿名 paging 实际 `Ok(...)` 且返回 A、B 共 3 条推荐记录。
- GREEN（真实修复）：`b1_cms_commend_lists_are_scoped` 1 passed；`--test nullable_create_time` 1 passed。
- 全量 `cargo test -p cms_assemble_control --lib`：445 passed; 2 failed; 4 ignored。两条失败与本改动无关：`u2_appconfig_roundtrip_real_db`（t397 管理门后的既有失败）、`log_family_frontend_and_backend_routes_are_bidirectionally_covered`（容器仅挂载 backend 找不到 frontend 源码，环境性失败）。
- 本任务创建的容器（t439-pg / t439-rust / t439-red）、网络（t439-net）、卷与临时 RED 文件已清理。

## ⑤ 结果与遗留风险

- 结果：两个 `/commend/list/paging` 读口现在要求登录，并按「本人推荐 / 可读文档 / 管理员」口径过滤；匿名 401、跨用户私有草稿 403/不可见，响应形状不变。
- 写侧评估（按任务要求仅评估、不扩大范围）：
  - `comment_u2_create`（`lib.rs:9659`）有 `require_session` 且校验文档存在，但未校验会话人对目标文档的读权限，理论上可往他人私有草稿写入评论；
  - `comment_commend_u3`（`lib.rs:11275`）有 `require_session` 且校验评论存在，但未校验会话人对该评论所属文档的读权限；另有同族 `comment_uncommend_u3`（`lib.rs:11313`）同样只看 `doc_id`/`person_id`。
  - 建议独立任务按 `cms_gate_document_read` 补齐上述写侧门并配 RED。
- 其它：容器内全量测试的两条环境/既有失败需在完整仓库挂载下复跑才能全绿；工作树中其它成员的未提交改动（augmentor、tests_u2.rs、processplatform 等）未触碰、未提交。
