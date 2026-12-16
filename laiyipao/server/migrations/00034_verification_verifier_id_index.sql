-- 00034_verification_verifier_id_index.sql — 最近验真查询的 verifier_id 前导索引
--
-- # 问题
--
-- AdminUserDetail 的「最近验真」段（internal/service/adminuserdetail.go 第 7 段）
-- 查的是「我发起的验真」∪「我的战报被别人验真」，原 SQL 是一条 OR：
--
--   WHERE verifier_id = $1
--      OR battle_id IN (SELECT id FROM battle_records WHERE user_id = $1)
--   ORDER BY id DESC LIMIT 10
--
-- replay_verifications 上有 (battle_id, ...) 索引，没有以 verifier_id
-- 打头、且按 id DESC 排好的索引：OR 一侧的等值条件完全用不上索引，
-- 再叠加 ORDER BY id DESC LIMIT 10，优化器只剩「倒扫主键 + 逐行过滤」
-- 一条路。战报与验真行越多，这段后台抽屉打开越慢。
--
-- # 修法
--
-- 建 (verifier_id, id DESC) 复合索引：等值 + 有序 LIMIT 都能走索引。
-- 查询侧同步拆成两路 top-10 再 UNION（见 adminuserdetail.go），
-- 保证结果集合、排序、LIMIT 与原 OR 完全一致（UNION 去重覆盖两路
-- 同时命中的行）。
--
-- # 为什么不用 CONCURRENTLY
--
-- 本仓库的迁移在单事务里跑（见 store.go 的 goose.NewProvider），
-- CREATE INDEX CONCURRENTLY 不能进事务块。
--
-- # 回滚
--
-- 本子项目此前没有任何 _rollback.sql 文件（那是 oa4rust 的惯例），
-- 下行统一走 goose 的 Down 段；本文件也有配对的 Down 段可 DROP INDEX。

-- +goose Up
CREATE INDEX idx_replay_verifications_verifier_id_id
    ON replay_verifications (verifier_id, id DESC);

-- +goose Down
DROP INDEX IF EXISTS idx_replay_verifications_verifier_id_id;
