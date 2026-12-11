-- 119_o10_projection_and_new_capabilities.sql
-- PC 10 菜单后端缺口：阶段二投影字段 + 阶段三新能力的真实存储列。
-- 全部列可空并使用 IF NOT EXISTS，存量数据不会被伪造填入；ROLLBACK 见同编号 rollback 文件。
-- 列名统一 snake_case：PostgreSQL 未加引号标识符会小写化，Rust 侧用同名读取，
-- API 输出仍按设计契约使用 camelCase（由投影层别名转换）。

-- 阶段二：待办投影字段的真实来源列（x_task 已有 process/application 由 033 补齐）。
ALTER TABLE x_task ADD COLUMN IF NOT EXISTS application_name TEXT;
ALTER TABLE x_task ADD COLUMN IF NOT EXISTS activity_name TEXT;
ALTER TABLE x_task ADD COLUMN IF NOT EXISTS due_time TIMESTAMP;

-- 阶段二：已办投影字段；完成时由 processplatform_service_processing 写 'completed'，
-- 历史行保持 NULL（列表投影返回空字符串，UI 显示「未知」，绝不伪造）。
ALTER TABLE pp_c_taskcompleted ADD COLUMN IF NOT EXISTS task_status TEXT;
-- 阶段三：已办 id → 流转 job id 同域映射（xjob 为 work id，非 job id）。
ALTER TABLE pp_c_taskcompleted ADD COLUMN IF NOT EXISTS job_id TEXT;

-- 阶段二：我发起的当前节点；由 processplatform_service_processing 发起时写初始节点。
ALTER TABLE x_work ADD COLUMN IF NOT EXISTS current_node TEXT;

-- 阶段三：团队归属。x_org_person 已存在 unit_id（部门）；leader_id 指向主管的 x_org_person.id，
-- team_name 为归属显示名。无归属时两列为 NULL，团队端点返回空集，不回退全量名册。
ALTER TABLE x_org_person ADD COLUMN IF NOT EXISTS leader_id TEXT;
ALTER TABLE x_org_person ADD COLUMN IF NOT EXISTS team_name TEXT;
CREATE INDEX IF NOT EXISTS idx_x_org_person_leader_id ON x_org_person (leader_id) WHERE deleted_at IS NULL;

-- 阶段三：审核意见审计表（发布/撤回均写真实操作人与意见）。
CREATE TABLE IF NOT EXISTS x_cms_review_audit (
    id TEXT PRIMARY KEY,
    document_id TEXT NOT NULL,
    action TEXT NOT NULL,
    opinion TEXT NOT NULL,
    operator TEXT NOT NULL,
    create_time TIMESTAMP NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_x_cms_review_audit_document ON x_cms_review_audit (document_id);
