-- 122_x_task_status_start_time_index_rollback.sql
-- 回滚 122：维护扫描的 (task_status, start_time) WHERE end_time IS NULL 部分索引。
DROP INDEX IF EXISTS idx_x_task_task_status_start_time;
