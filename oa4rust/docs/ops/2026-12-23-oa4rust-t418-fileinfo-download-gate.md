# t418 cms fileinfo 下载/元数据族读门收口

- 任务：t418
- attempt：f39e4097-e677-4506-920f-655f56f3cd8c
- 成员：oa-owner-2
- 日期：2026-12-23
- 范围：oa4rust/backend/crates/cms_assemble_control
- 提交：f943d22eb（代码+测试）；本文档单独提交

## ① 依据/问题

- IDOR-P2-11（t237/t254）：`GET /fileinfo/download/document/{id}` 族无 Session，
  返回文件名/size/upload_person 等附件元数据，任意登录用户可按 id 读取他人文档的附件。
- 路由：`cms_assemble_control/src/routes.rs:373`（download）、`:693`（batch）、
  `:694`（stream）、`:695`（transfer）。
- 前端真实调用：`oa4rust/frontend/packages/apis/src/index.ts:557`（download）、
  `:561`（batchDownload），接口形状必须保持。
- 同文件前序修复（t395）收口了 fileinfo base64、document list、script appInfo；
  本任务收口下载/元数据族。

## ② 根因

- 五个 handler 不取 Session：document 族直接按 doc_id 查附件元数据，
  fileinfo 族按 id 查，均无归属校验。
- 同文件已有统一读门 `cms_gate_document_read` / `cms_gate_fileinfo_read`
  （底层 `cms_read_gate`：`$1` 目标 id、`$2` person、`$3` 是否管理员），但下载族没有接入。

## ③ 改动

- `cms_assemble_control/src/lib.rs`：
  - `fileinfo_batch_download_doc_docId_site_site`、`fileinfo_download_document_id`、
    `fileinfo_download_document_id_stream`：新增 `Option<Extension<Session>>` 参数，
    `require_session` 后走 `cms_gate_document_read`（NotFound→404、Forbidden→403）。
  - `fileinfo_download_transfer_flag_flag`：同上，但以 flag 走 `cms_gate_fileinfo_read`。
  - `fileinfo_id_binary_base64_size`：以 id 走 `cms_gate_fileinfo_read`。
  - 另含 t417 代码的 rustfmt 归一（comment COUNT 查询换行）。
- `cms_assemble_control/src/security_gate_tests_read_a_b1.rs`：
  新增 `b1_cms_fileinfo_download_family_reads_document_acl` 与 5 个 helper。
  夹具：A 的草稿文档 + 已发布文档各一行 fileinfo，`original_name` 为 canary。
  断言：B（同租户他人）与匿名在五个端点均被拒且响应不含 canary；
  正控制 A（属主）、B（已发布文档）、管理员必须拿到 canary；结尾清理。
- anonymous_* 变体（routes.rs:372/:763）不在本族，未改，归 t419。

## ④ 验证

环境：宿主可跑 rustfmt/clippy/check；真实测试在 `rust:1.100-bookworm` 容器
（固定已装工具链 1.100.1，离线）＋本任务创建的 PG16 容器中执行；
131 条正向迁移以 psql 方式应用（预建 `schema_migrations`，按 `migrate.rs` 的发现规则）。

- `cargo fmt -p cms_assemble_control -- --check`：PASS（宿主）。
- `cargo clippy -p cms_assemble_control --all-targets -- -D warnings`：PASS（宿主）。
- RED（临时变体：保留会话参数、去掉归属门）：新测试 FAILED，
  「B 访问 download 必须被拒，实际 Ok(... originalName: r6a1-fi-original-name-of-a ...)」。
- GREEN（真实修复）：新测试 1 passed。
- `cargo test -p cms_assemble_control --lib`：443 passed; 2 failed; 4 ignored。
  两条失败与本次改动无关：
  - `u2_appconfig_roundtrip_real_db`：t397 管理门后的既有失败（t417 已复现）。
  - `log_family_frontend_and_backend_routes_are_bidirectionally_covered`：
    容器只挂载 backend，测试找不到 frontend 源码目录，属环境性失败。

## ⑤ 结果与遗留风险

- 结果：五个下载/元数据 handler 现在要求登录，并按文档/fileinfo 读 ACL 校验；
  跨用户与匿名访问被拒，接口响应形状不变。
- 遗留：
  - `anonymous_fileinfo_download_document_id(_stream)`（routes.rs:372/:763）仍无会话，归 t419。
  - `fileinfo_id`（:4762）：t254 原行号已漂移；该 handler 已有属主/管理员门，无需再改。
  - 容器内全量测试的环境性失败需在完整仓库挂载下复跑才能全绿；
    容器无 clippy 组件且离线，clippy 以宿主结果为准。
  - 工作树中其他未提交改动（tests_u2.rs 的 rustfmt hunk、augmentor 文件）不属本任务，未提交。
