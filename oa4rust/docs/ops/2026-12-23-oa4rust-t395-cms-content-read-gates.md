# oa4rust t395 cms 内容读端点权限门收口：fileinfo base64/list、document data、script

- 任务：t395 oa4rust cms 内容读三端点权限门收口（fileinfo base64 / document data / script），并入 t392 复核补充的 `fileinfo_list_all`
- 执行主体：oa-owner-2
- 日期：2026-12-23
- 父提交：`a80b4fbc1`（t358 台账后）
- 代码提交：`d618687be`、`4c3636b67`
- 判定：完成（待 captain 复核）

## 依据

- 承接 t390 只读盘点的 P1 候选（IDOR-10/11 与 fileinfo 内容读链），范围仅 `oa4rust/`，先 RED 后 GREEN，真库定向测试，五段式台账。
- `docs/ops/2026-12-23-oa4rust-idor-register.md`：IDOR-10（document list data）、IDOR-11（script appInfo）、P2-12（fileinfo base64，原行号已漂移）。
- t392 复核补充：`fileinfo_list_all`（`GET /fileinfo/list/all`，`routes.rs:476`）无 Session 返回全部 `x_cms_fileinfo`，可枚举 id 后配合 base64 端点读内容，故同批收口；同体兄弟 `fileinfo_list_document_documentId`（`routes.rs:477`）一并处理。
- t400 验收预案三点：① script 授权口径（creator 是否足够）；② fileinfo 404 与 document data 403 语义是否可接受；③ `fileinfo_list_filter` 同族无会话读是否属本任务。
- 现有门基建：`cms_read_gate`（`src/lib.rs:8290`，参数 $1 id / $2 会话人 / $3 是否管理员）、`CMS_DOCUMENT_READ_ALLOWED_SQL`（published 全员、creator/author 本人、admin）、`require_session`（:8253）。

## 改动

- `backend/crates/cms_assemble_control/src/lib.rs`
  - 新增 `CMS_FILEINFO_READ_ALLOWED_SQL` / `CMS_FILEINFO_READ_EXISTS_SQL` / `cms_gate_fileinfo_read`：文件信息可读 = 文档可读（published / creator / author）或上传人本人或文件 `creator` 本人或 admin。
  - 新增 `CMS_FILEINFO_LIST_SQL` / `fileinfo_list_readable`：与单条门同谓词的行级过滤，支持按 `documentId` 过滤。
  - `fileinfo_list_all`、`fileinfo_list_document_documentId`：补 `Option<Extension<Session>>` + `require_session`，改用 `fileinfo_list_readable`（后者使用路径参数，不再忽略）。
  - `fileinfo_binary_base64_u3`（`GET /fileinfo/{id}/binary/base64/{size}`）：补 Session + `cms_gate_fileinfo_read`，越权统一 404（不区分存在性）。
  - `document_list_document_data_u3`（`POST /document/list/document/data`）：补 Session；空 `docIds` 只回可读文档（不再全表 LIMIT 50）；指定 id 时按可读谓词查询，存在但不可读则 403。
  - `script_load_u3`（`POST /script/{uniqueName}/appInfo/{appFlag}`）：补 Session；按 `creator` 属主、`x_cms_appinfo.manager`（应用属主）或 admin 校验，非属主 403，脚本源码不外泄。
  - `fileinfo_list_filter`（无路由死代码）：同构 `require_session` + `fileinfo_list_readable`，防止未来接线时复泄。
- 新增 `backend/crates/cms_assemble_control/tests/t395_cms_content_read_gate_contract.rs`：真库契约（独立 scratch 库 + 迁移 + 种子），覆盖四组端点的匿名/跨人/属主/admin 臂。

## 验证

- RED（修复前）：`cargo test -p cms_assemble_control --test t395_cms_content_read_gate_contract -- --nocapture`，1 failed；13 条断言失败，实测匿名与 B 均 200 且泄露：`fileinfo` base64、document data 全表/指定 id、script 源码、fileinfo 列表条目。
- GREEN（修复后）：同一命令 1 passed / 0 failed；`T395_FILEINFO_BOB status=404 leaked=false`、`T395_DOCDATA_BOB_EMPTY status=200 leaked=false`、`T395_SCRIPT_BOB status=403 leaked=false`、`T395_FILEINFO_LIST_BOB status=200 leaked=false`、`T395_CMS_CONTENT_READ_GATE_ALL_OK`；补充批后 app manager 200 臂与 `fileinfo_list_filter` 源码守卫同测通过。
- 回归：`cargo test -p cms_assemble_control` 的 7 个集成目标逐个运行，8 passed / 0 failed（appdict_path_levels 1、null_config_max_category_count 1、nullable_create_time 1、r600_document_filter_contract 2、r642_cms_file_upload_owner_fix_contract 1、t210_null_file_size 1、t395 1）。
- 静态检查：`cargo clippy -p cms_assemble_control --lib -- -D warnings` 通过（exit 0）。
- 有库说明：本机 5432 有 PostgreSQL，测试用 `DATABASE_URL` 指向本地库、`MIGRATIONS_DIR=backend/migrations`；无库环境该契约测试会失败（需要真库）。
- 未跑项（不是通过）：`cargo test -p cms_assemble_control --lib` 当前无法编译，原因是共享工作树里他人未提交的 `src/security_gate_tests.rs`（t397 进行中）缺 `Extension`/`Path`/`AppError` 导入；本任务未触碰该文件，待其完成后补跑。

## 结果

- cms 四个内容/条目读端点由「任意登录用户按 id 读」收口为「Session + 读权限」：匿名 401、非属主 403/404 且无内容、属主与 admin 200。
- 空 `docIds` 不再返回全表文档；`documentId` 路径参数生效。

## t400 验收预案回应

1. **script 授权口径**：仅 creator 不够。脚本是应用资产，应用 `manager` 也应能管理本应用脚本；已实现为 `creator` / `x_cms_appinfo.manager` / admin 三者之一，非属主仍 403。未放开给任意登录用户。
2. **404 与 403 的差异**：可接受且有意为之。单对象内容读（fileinfo base64）对无权统一 404，避免存在性探测；批量 id 列表（document data）对「指定了存在但不可读的 id」返回 403，让客户端能定位并修正请求，空列表仍 200。两条路径都有契约断言；若后续要求统一，可改为全量过滤并在响应中回带被忽略的 id。
3. **`fileinfo_list_filter`**：无路由死代码，当前不可利用，严格说不属越权面；但其函数体与已修端点同族同体，已在本任务内顺手同构收口（Session + 读过滤）并加源码守卫，故列为已办而非遗留。

## 遗留风险

- `anonymous_fileinfo_list_document_documentId`（`src/routes.rs:761`，`src/lib.rs:734`）是匿名路由，仍返回全部 `x_cms_fileinfo` 元数据；匿名通道口径需单独评估。
- document data 对 `published` 文档保持全员可读（既有产品口径），返回列为 `SELECT *`，如含敏感字段需另议投影。
- P2/P3 其余条目与 IDOR register 的其余待办按队列另办。

## 元数据 6 项

| 项 | 值 |
|---|---|
| 任务与尝试 | t395 / attempt 2 `6924b585-0c25-44ca-9dfd-4f3a8a31d1a4`（attempt 1 被重新派发，已作废） |
| 范围 | 仅 `oa4rust/`（未触碰浏览器令牌与其他子项目） |
| 红绿证据 | RED：13 条断言失败，匿名/B 200 且泄露；GREEN：匿名 401、B 403/404 且无内容、A/admin 200 |
| 定向测试计数 | t395 契约 1 passed 0 failed；cms 集成 8 passed 0 failed；clippy 0 warning |
| 提交分组 | 代码+测试 `d618687be`、补充 `4c3636b67`；台账文档本批追加提交 |
| 未解决项 | lib 测试待他人 t397 改动完成后补跑；匿名 fileinfo 路由；P2/P3 其余 |
