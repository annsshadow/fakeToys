# t419 anonymous fileinfo list 遗留收尾

- 任务：t419
- attempt：37b35ff1-e06f-4e00-acd5-2f5e793f353c
- 成员：oa-owner-2
- 日期：2026-12-23
- 范围：oa4rust/backend/crates/cms_assemble_control
- 提交：be30ff91f（代码+测试）；本文档单独提交

## ① 依据/问题

- t412 C4（t395 遗留）：`GET /anonymous/fileinfo/list/document/{documentId}`
  （`routes.rs:761` → `lib.rs:734-738`）对匿名调用者执行
  `list_from_table_filtered_legacy(&pool, "x_cms_fileinfo", "deleted_at IS NULL", &[])`，
  整表 `SELECT *` 返回全部附件元数据（original_name、upload_person、doc_id 等），
  且完全忽略 `documentId` 路径参数。
- 同文件非匿名版本 `fileinfo_list_document_documentId`（`lib.rs:4392`）
  早已是 `require_session` + `fileinfo_list_readable(Some(document_id))`，
  两者口径不一致。

## ② 根因

- anonymous 前缀让该 handler 绕过登录要求；handler 自身既不取 Session，
  也没有把 `documentId` 交给任何归属/读权限过滤。
- 现成的 `CMS_FILEINFO_LIST_SQL` + `fileinfo_list_readable` 已实现
  「本人上传 / 文件创建者 / 可读文档（published、creator、author_id）/ 管理员」行过滤，
  但该路由没有接入。

## ③ 改动

- `cms_assemble_control/src/lib.rs`：
  `anonymous_fileinfo_list_document_documentId` 改为接收
  `Option<Extension<Session>>` 与 `Path(document_id)`，`require_session` 后调用
  `fileinfo_list_readable(&pool, &session, Some(&document_id))`；响应信封不变。
- `cms_assemble_control/src/security_gate_tests_read_a_b1.rs`：
  新增 `b1_cms_anonymous_fileinfo_list_requires_session_and_scope` 与 `fileinfo_list` helper。
  夹具：A、B 各一份草稿文档 + fileinfo 行（original_name 为 canary）。
  断言：匿名 401；B 按 A 的文档 id 列表不得出现 A 的 canary；
  正控制 B 看自己文档、A 看自己文档均能看到各自 canary；结尾清理。

## ④ 验证

环境：宿主跑 rustfmt/clippy/check；真实测试在 `rust:1.100-bookworm` 容器
（固定已装工具链 1.100.1，离线）＋本任务创建的 PG16 容器中执行；
131 条正向迁移按 `migrate.rs` 的发现规则以 psql 应用。

- `cargo fmt -p cms_assemble_control -- --check`：PASS（宿主）。
- `cargo clippy -p cms_assemble_control --all-targets -- -D warnings`：PASS（宿主）。
- RED（临时变体：保留新签名、恢复整表无门列表）：新测试 FAILED，
  匿名实际 `Ok(...)` 且返回 A、B 两条 `original_name`。
- GREEN（真实修复）：新测试 1 passed。
- `cargo test -p cms_assemble_control --lib`：444 passed; 2 failed; 4 ignored。
  两条失败与本次改动无关：
  - `u2_appconfig_roundtrip_real_db`：t397 管理门后的既有失败（t417 已复现）。
  - `log_family_frontend_and_backend_routes_are_bidirectionally_covered`：
    容器只挂载 backend，测试找不到 frontend 源码目录，属环境性失败。

## ⑤ 结果与遗留风险

- 结果：anonymous fileinfo list 现在要求登录，并按 `documentId` + fileinfo 读 ACL 过滤；
  匿名与跨用户读取被拒，响应形状不变。
- 遗留：
  - 同前缀的 `anonymous_fileinfo_download_document_id(_stream)`（`routes.rs:372/:763`）
    仍无会话，不在本任务范围，需后续任务收口。
  - 容器内全量测试的环境性失败需在完整仓库挂载下复跑才能全绿；
    容器无 clippy 组件且离线，clippy 以宿主结果为准。
  - 工作树中其他未提交改动（laiyipao 文件、tests_u2.rs 的 rustfmt hunk、augmentor lock）
    不属本任务，未提交。
