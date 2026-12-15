-- 120_add_core_foreign_keys_rollback.sql
-- 回滚 120：只删本迁移加的外键约束，不动数据、不动表。
ALTER TABLE IF EXISTS auth_person_role DROP CONSTRAINT IF EXISTS fk_auth_person_role_person;
ALTER TABLE IF EXISTS x_bbs_user_info DROP CONSTRAINT IF EXISTS fk_x_bbs_user_info_person;
ALTER TABLE IF EXISTS x_bbs_reply DROP CONSTRAINT IF EXISTS fk_x_bbs_reply_topic;
