-- 119_o10_projection_and_new_capabilities_rollback.sql
-- 回滚 119：仅删新列/表/索引，保留 119 之前的存量结构；不处理 119 之前已有的同名列。
DROP INDEX IF EXISTS idx_x_cms_review_audit_document;
DROP TABLE IF EXISTS x_cms_review_audit;

DROP INDEX IF EXISTS idx_x_org_person_leader_id;
ALTER TABLE x_org_person DROP COLUMN IF EXISTS team_name;
ALTER TABLE x_org_person DROP COLUMN IF EXISTS leader_id;

ALTER TABLE x_work DROP COLUMN IF EXISTS current_node;

ALTER TABLE pp_c_taskcompleted DROP COLUMN IF EXISTS job_id;
ALTER TABLE pp_c_taskcompleted DROP COLUMN IF EXISTS task_status;

ALTER TABLE x_task DROP COLUMN IF EXISTS due_time;
ALTER TABLE x_task DROP COLUMN IF EXISTS activity_name;
ALTER TABLE x_task DROP COLUMN IF EXISTS application_name;
