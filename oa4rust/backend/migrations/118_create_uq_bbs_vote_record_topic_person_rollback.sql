-- 118_create_uq_bbs_vote_record_topic_person_rollback.sql
-- 仅删除唯一索引；历史重复投票数据的去重不可逆，不在此回退。
DROP INDEX IF EXISTS uq_bbs_vote_record_topic_person;
