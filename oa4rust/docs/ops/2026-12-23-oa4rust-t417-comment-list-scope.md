# t417 cms comment list 全租户读门收口

## ① 问题

- IDOR-P2-14（t412 C2）：评论列表端点向任意登录用户返回全租户评论的
  `content`/`person_id`/`doc_id` 等整行数据：
  - `PUT /comment/list/{page}/size/{size}` 与 `POST .../mockputtopost`
    （`cms_assemble_control/src/routes.rs:577-578` → `lib.rs:9478-9519`，`SELECT *`）；
  - `PUT /comment/list/{id}/next/{count}`、`/prev/{count}` 及各 mockputtopost
    （`routes.rs:640-643` → `lib.rs:2092/2100/2108/2116/2124/2132`，六个 legacy 变体忽略路径参数、整表列表）。
- `/cms` 在 rbac 中只有 Authenticated，没有针对评论的 handler 级授权；
  单条读门 `CMS_COMMENT_READ_ALLOWED_SQL`（`lib.rs:8285`）早已存在，但列表完全没用它。

## ② 根因

- 列表 handler 不取 Session，SQL 只带 `deleted_at IS NULL`，把「登录」当成「可读全部」。
- 同一条 ACL 只在 `comment_id` 单条读时执行（`cms_gate_comment_read`），
  列表与单条两套口径不一致：知道 id 会被 403，列一遍却全拿到。

## ③ 改动

- `cms_assemble_control/src/lib.rs`：
  - 新增 `CMS_COMMENT_LIST_VISIBLE_SQL`：与 `CMS_COMMENT_READ_ALLOWED_SQL` 同口径的行过滤
    （评论作者 `person_id = $1` / 可读文档 `published`、`d.creator`、`d.author_id` / `$2` 管理员）。
  - 新增 `comment_list_legacy`：`require_session` → `is_admin` → 带过滤条件的 `list_from_table_filtered_legacy`。
  - 六个 legacy 列表 handler 全部接收 `Option<Extension<Session>>` 并委托给该 helper。
  - `comment_u2_list_page_size_size` 接收 Session；COUNT 与数据查询改用同一过滤条件
    （`$1` 会话人、`$2` 管理员、`$3` size、`$4` offset），响应信封 `{count,page,size,data}` 不变。
- `cms_assemble_control/src/security_gate_tests_read_a_b1.rs`：新增
  `b1_cms_comment_lists_are_scoped`（真实路由栈 + 真库夹具）：
  匿名三条列表 URI 必须 401；B 可见自己的评论（含其在 A 草稿上的评论）与已发布文档评论、
  不可见 A 草稿上的他人评论；A 作为草稿属主可见其文档下全部评论、不可见 B 自己草稿上的评论；管理员全量可见。
- `cms_assemble_control/src/tests_u2.rs`：随门更新既有用例
  （`u2_comment_routes_reachable` 列表无会话改为期望 401；`u2_comment_create_paging_delete_real_db` 分页调用带会话）。

## ④ 验证

环境：Windows 宿主无法链接 `printpdf.dll`（`ld.exe: error: export ordinal too large`），
按 `backend/README.md` 在 `rust:1.100-bookworm` 容器（cargo 1.100.1）+ 本任务创建的 PG16 容器
（131 条迁移由预编译二进制 `--migrate-only` 应用）中验证；Docker 只承载测试基础设施，收尾删除。

- RED（`lib.rs` 改动 stash、断言保留）：
  `cargo test -p cms_assemble_control --lib b1_cms_comment_lists_are_scoped`
  → FAILED：匿名 `PUT /comment/list/1/size/50` 实际 200，返回 4 行含
  `"content":"r6a1-list-body-of-a"`、`"person_id":"r6a1-a"` 等全租户数据；断言期望 401。
- GREEN（恢复改动）：同命令 → 1 passed; 0 failed。
- crate 全量 lib：443 passed; 1 failed; 4 ignored。
  唯一失败 `u2_appconfig_roundtrip_real_db` 为既有失败：t397 给 `GET /appconfig/{id}` 加了
  Session+admin，该用例仍无会话调用；把本任务 `lib.rs` 改动 stash 后单跑仍 FAILED，与本任务无关。
- `cargo check -p cms_assemble_control --all-targets --locked`：通过。
- 未跑项（不是通过）：Windows 宿主 cargo test 无法链接（工具链限制）。

## ⑤ 结果与遗留风险

- 结果：评论列表（分页 + 六个 legacy 变体）从「任意登录用户读全租户」收口为
  「会话必填 + 与单条读门同口径的行过滤」；响应形状不变，前端契约不受影响。
- 遗留风险：
  - 六个 legacy 变体仍忽略路径参数，且 PUT/POST 映射到只读列表属假写别名（t282 维度），本任务只补读门。
  - rbac `/cms` 仍只到 Authenticated；当前依赖 handler 门，是否再降级待团队统一。
  - `u2_appconfig_roundtrip_real_db` 既有失败需单独修复（非本任务引入）。

## 元数据 6 项

| 项 | 值 |
|---|---|
| 任务与尝试 | t417 / attempt 2 `30273b40-9aba-42cd-a689-7a38bd3617f6`（attempt 1 被重新派发，已作废） |
| 范围 | 仅 `oa4rust/backend/crates/cms_assemble_control` 与 `oa4rust/docs/ops`（未触碰浏览器令牌与其他子项目） |
| 依据 | t412 C2（IDOR-P2-14，IDOR register） |
| 红绿证据 | RED：匿名列表 200 且含 A 的 content；GREEN：1 passed |
| 定向测试计数 | 新契约 1 passed；crate 全量 443 passed / 1 failed（既有 appconfig）/ 4 ignored |
| 提交分组 | 代码+测试一个提交；台账与 register 追加提交 |
