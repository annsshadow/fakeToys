-- 124_drop_redundant_prefix_indexes.sql
-- 删除 4 条被更长索引前缀覆盖、且实测删除后查询不变差的索引（只删索引，不改查询）。
--
-- 实测方法（t641）：一次性 PG + 全部迁移，关并行，每查询 6 轮取中位，20 万行/表。
--   idx_auth_person_identity_person (auth_person_identity.person_id)
--       被 auth_person_identity_pkey (person_id, identity_id) 覆盖：0.139 → 0.134 ms（−3.6%）
--   idx_auth_person_role (auth_person_role.person_id)
--       被 auth_person_role_pkey (person_id, role_id, unit_id) 覆盖：0.119 → 0.100 ms（−16.3%）
--   idx_x_cms_commend_doc (x_cms_commend.doc_id)
--       被 idx_x_cms_commend_doc_create_time (doc_id, deleted_at, create_time DESC) 覆盖：
--       COUNT 0.062 → 0.053 ms（−15.2%）；ORDER BY 0.056 → 0.052 ms（−6.3%）
--   idx_x_correlation_from (x_correlation.from_type, from_bundle)
--       被 idx_x_correlation_from_site (from_type, from_bundle, site) 覆盖：2.405 → 1.998 ms（−16.9%）
--
-- 刻意**不删** idx_x_record_work：删后 `SELECT id FROM x_record WHERE work_id = $1`
-- 从 0.109 ms 变为 0.138 ms（+26.6%，超过 10% 判据），故保留。
DROP INDEX IF EXISTS idx_auth_person_identity_person;
DROP INDEX IF EXISTS idx_auth_person_role;
DROP INDEX IF EXISTS idx_x_cms_commend_doc;
DROP INDEX IF EXISTS idx_x_correlation_from;
