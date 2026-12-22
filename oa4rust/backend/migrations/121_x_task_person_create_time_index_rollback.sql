-- 121_x_task_person_create_time_index_rollback.sql
-- 回滚 121：待办分页的 (person, create_time DESC) 部分索引。
DROP INDEX IF EXISTS idx_x_task_person_create_time;
