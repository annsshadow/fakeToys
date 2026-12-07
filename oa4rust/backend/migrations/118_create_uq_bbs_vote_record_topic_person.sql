-- 118_create_uq_bbs_vote_record_topic_person.sql
-- R269 一人一票语义：x_bbs_vote_record 的 (topic_id, person) 须唯一。缺唯一约束时，
-- 同一人对同一话题可重复插入投票记录，u2_vote_submit 的 vote_count 累加无守卫，
-- 反复提交即可刷高票数，破坏投票公信力。
-- 参照 085_calendar_mind_u2_columns.sql:26/:58 的 (实体, person) UNIQUE INDEX 惯例
-- （uq_cal_calendar_follow / uq_x_mind_share）。
-- 幂等：先去重历史重复（同一 topic_id+person 保留 ctid 最小的一行，参照 109 范式），
-- 再建唯一索引；topic_id / person 为 NULL 时 UNIQUE 允许多个 NULL，无需处理。
-- 历史重复数据去重不可逆，回滚（仅删索引）见 118_..._rollback.sql。

DELETE FROM x_bbs_vote_record a
USING x_bbs_vote_record b
WHERE a.ctid < b.ctid
  AND a.topic_id = b.topic_id
  AND a.person = b.person;

CREATE UNIQUE INDEX IF NOT EXISTS uq_bbs_vote_record_topic_person
    ON x_bbs_vote_record (topic_id, person);
