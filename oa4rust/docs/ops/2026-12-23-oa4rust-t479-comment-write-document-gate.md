# t479：cms 评论写侧三端点补目标文档读权限门台账

## 元数据（6 项）

| 项 | 值 |
| --- | --- |
| 任务 ID | t479（attempt `8fa5fce3-a7b1-4268-a500-47549f2daf89`） |
| 负责人 | oa-owner-2 |
| 日期 | 2026-12-23 |
| 提交 | 见本文件所在提交（追加提交，不改写历史） |
| 范围 | `oa4rust/backend/crates/cms_assemble_control/`（仅 oa4rust/） |
| 状态 | 完成；真库全量 448 passed / 0 failed / 4 ignored；无库与有库均实测 |

## 一、依据

- t439 遗留：评论写侧三个端点有会话但未校验目标文档读权限：
  - `comment_u2_create`（`POST /comment`）：只 `SELECT 1 FROM x_cms_data_document WHERE id = $1`，
    任何登录用户可对他人草稿评论；
  - `comment_commend_u3`（`GET /comment/{id}/commend`）与 `comment_uncommend_u3`
    （`GET /comment/{id}/uncommend`）：只按评论 id 取 `doc_id` 后写/删 `x_cms_commend`，
    不校验对目标文档的读权限。
- cms §3 读口径已由 `cms_gate_document_read`（`CMS_DOCUMENT_READ_ALLOWED_SQL`）实现：
  `published` 全员（含匿名）可读；`draft` 仅 `creator`/`author_id` 本人；管理员全部可读。

## 二、改动

仅 3 个文件（相对路径）：

1. `oa4rust/backend/crates/cms_assemble_control/src/lib.rs`
   - `comment_u2_create`：`require_session` 后，用 `docId` 调 `cms_gate_document_read`；
     `NotFound` → `AppError::NotFound`（404）、`Forbidden` → `AppError::Forbidden`（403），
     删除原先只查存在性的 `SELECT 1`。
   - `comment_commend_u3`：按评论取 `doc_id` 后调 `cms_gate_document_read`，同上映射 404/403。
   - `comment_uncommend_u3`：同上（会话为必选 `Extension`）。
2. `oa4rust/backend/crates/cms_assemble_control/src/security_gate_tests_read_a_b1.rs`
   - 新增真库测试 `b1_cms_comment_writes_enforce_document_read_gate`：
     匿名评论/推荐 → 401；B 对 A 草稿评论、推荐、取消推荐 → 403；
     评论不存在文档 → 404；越权评论不得落库；正控制 A 评论自己草稿、
     B 评论已发布文档、A 推荐/取消推荐均成功。
   - `seed_admin` 的 `auth_person` 冲突处理改为 `ON CONFLICT (unique_id) DO NOTHING`，
     避免并行测试重复插入同一 `unique_id` 时唯一键冲突。
3. `oa4rust/backend/crates/cms_assemble_control/src/tests_u3.rs`
   - `u3_comment_commend_roundtrip_real_db`：补目标文档夹具（published，`OWNER` 为 creator/author），
     并用后清理；原用例评论指向不存在的 `u3-doc`，新门会正确返回 404。

## 三、验证

命令均在 Linux `rust:1.100-bookworm` 容器（连本任务专用 PG16 容器、挂载工作树）内执行：

- RED（先写用例、未改 handler）：`cargo test -p cms_assemble_control --lib b1_cms_comment_writes_enforce_document_read_gate`
  - 首轮：夹具 SQL 续行反斜杠写错（语法错误），修正后：
  - 第二轮失败：`assertion failed: matches!(comment_create(&pool, Some(B), &doc_a, "r6a1-b-intrusion").await, Err(AppError::Forbidden))`
    —— 越权评论未被拒绝（RED 成立）。
- GREEN（改 handler 后）：同一测试 `1 passed; 0 failed`。
- 定向：`cargo test -p cms_assemble_control --lib b1_cms_comment_` → 3 passed / 0 failed。
- 全量：`cargo test -p cms_assemble_control --lib` → 448 passed / 0 failed / 4 ignored。
- `rustfmt --edition 2024 --check`（三文件）OK。
- `cargo clippy -p cms_assemble_control --lib --tests -- -D warnings` OK。
- 无库环境：上述测试在 `is_db_available()` 为 false 时显式跳过（既有守卫，不静默）。

## 四、结果

- 三端点均按 `cms_gate_document_read` 收口：不存在 → 404，无读权限 → 403，
  有读权限（published / 属主 / 管理员）→ 原行为不变。
- 交叉回归修复：推荐往返用例补夹具；测试夹具唯一键冲突修复。
- 全量真库 cms 库测试零失败。

## 五、遗留风险

- 评论列表读侧（t417 已加可见性过滤）与本写侧门共用同一谓词，但分别实现
  （列表用 `EXISTS` 子查询、单条门用 `cms_read_gate`），未来改 ACL 需两处同步。
- `comment_uncommend_u3` 的会话参数是必选 `Extension`，匿名由路由层 401 拦截；
  测试未直接覆盖匿名分支（无法构造无 Extension 的 handler 调用）。
- 推荐/取消推荐仍以 `doc_id` 粒度操作（`DELETE ... WHERE doc_id AND person_id`），
  多评论同文档时取消推荐会清掉该文档全部本人推荐；本次未改该语义（超出本任务范围）。
