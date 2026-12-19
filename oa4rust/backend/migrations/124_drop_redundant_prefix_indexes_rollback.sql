-- 124_drop_redundant_prefix_indexes_rollback.sql
-- 回滚 124：按原定义恢复被删除的 4 条索引（与 pg_indexes 里的原 indexdef 逐字一致）。
CREATE INDEX IF NOT EXISTS idx_auth_person_identity_person ON auth_person_identity (person_id);
CREATE INDEX IF NOT EXISTS idx_auth_person_role ON auth_person_role (person_id);
CREATE INDEX IF NOT EXISTS idx_x_cms_commend_doc ON x_cms_commend (doc_id);
CREATE INDEX IF NOT EXISTS idx_x_correlation_from ON x_correlation (from_type, from_bundle);
