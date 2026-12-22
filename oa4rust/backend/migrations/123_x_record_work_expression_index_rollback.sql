-- 123_x_record_work_expression_index_rollback.sql
-- 回滚 123：x_record 的 work 维度表达式索引。
DROP INDEX IF EXISTS idx_x_record_work_expr;
